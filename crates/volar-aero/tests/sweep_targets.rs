//! T1560: a sweep parameter named after a trim target of the base run case
//! (`CL`, `CY`, `Cl`, `Cm`, `Cn`) sets the value its variable is trimmed
//! to at each point, bit for bit as the run case edited so trims alone;
//! a target the base case has no use for is refused with its line.

use std::path::PathBuf;
use volar_aero::exec::{
    AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, case_constraints, exec,
};
use volar_aero::sweep::{
    TARGET_NAMES, failed_parameters, parameter_column, read_sweep_file_csv, run_sweep_file,
};
use volar_testdata::workspace_root;

fn model(name: &str) -> PathBuf {
    workspace_root().join(format!("reference/avl-3.52/runs/{name}.avl"))
}

fn folder(name: &str, sweep: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-sweep-targets-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("sweep.toml"), sweep).unwrap();
    d
}

fn head(name: &str, case: usize, params: &str, columns: &str) -> String {
    format!(
        "[sweep]\nmodel = {:?}\ncase = {case}\n\n{params}\n[output]\ncolumns = [{columns}]\n",
        model(name).display().to_string()
    )
}

fn param(path: &str, values: &str) -> String {
    format!("[[parameter]]\npath = \"{path}\"\nvalues = [{values}]\n\n")
}

fn run(name: &str, sweep: &str) -> Result<String, String> {
    let d = folder(name, sweep);
    let r = run_sweep_file(&d.join("sweep.toml"), AxisOptions::default(), None)
        .map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&d);
    r
}

fn base(name: &str, case: usize) -> (volar_io::case::Case, RunConstraints) {
    let p = model(name);
    let loaded = volar_io::case::load_with(
        &p,
        &volar_io::case::companion_path(&p, "mass"),
        &volar_io::case::companion_path(&p, "run"),
    )
    .unwrap();
    let n = loaded.avl.control_names().len();
    let c = case_constraints(&loaded.run, &loaded.avl.header, n, case - 1).unwrap();
    (loaded, c)
}

/// Every row of a sweep over all five kinds of target, on plane.run case 1
/// (alpha -> CL, aileron -> Cl, elevator -> Cm, rudder -> Cn), is the case
/// with those `CONVAL`s trimmed alone.
#[test]
fn every_target_sets_its_constraint() {
    // CONVAL's index (from 0) of each name, as AINDEX.INC numbers them.
    let index = |n: &str| match n {
        "CL" => 5,
        "CY" => 6,
        "Cl" => 7,
        "Cm" => 8,
        _ => 9,
    };
    for (n, c) in TARGET_NAMES {
        assert_eq!(c.index(), index(n) + 1, "{n}");
        assert_eq!(parameter_column(n), format!("target({n})"));
    }
    assert_eq!(parameter_column("alpha"), "alpha");
    let names = ["CL", "Cl", "Cm", "Cn"];
    let sweep = head(
        "plane",
        1,
        &[
            param("CL", "0.3, 0.5, -0.1, 0"),
            param("Cl", "0, 0.001"),
            param("Cm", "0, -0.02"),
            param("Cn", "0.0005"),
        ]
        .concat(),
        "\"CL\", \"CD\", \"Cl\", \"Cm\", \"Cn\"",
    );
    let text = run("all", &sweep).unwrap();
    assert_eq!(
        text.lines().next(),
        Some(
            "target(CL),target(Cl),target(Cm),target(Cn),CL,CD,Cl,Cm,Cn,iterations,\
             trim(alpha),trim(aileron),trim(elevator),trim(rudder),error"
        )
    );
    let table = read_sweep_file_csv(&text).unwrap();
    assert_eq!(table.parameters, names.map(parameter_column));
    assert_eq!(table.rows.len(), 16);
    let (case, c0) = base("plane", 1);
    let dir = model("plane").parent().unwrap().to_path_buf();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    for row in &table.rows {
        let mut c = c0.clone();
        for (n, &x) in names.iter().zip(&row.values) {
            c.conval[index(n)] = x;
        }
        let start = Session::new().start(&c, mesh.n_controls);
        let t = exec(
            &case.avl,
            &mesh,
            &c.icon,
            &c.conval,
            &start,
            &[],
            TRIM_ITERATIONS,
            AxisOptions::default(),
            c.xyz_ref,
        )
        .unwrap();
        let v = row.result.as_ref().unwrap();
        let l = &t.solution.totals.loads;
        for (k, want) in [
            (0, l.cl),
            (1, l.cd),
            (3, l.cm.y),
            (5, t.steps.len() as f64),
            (7, t.point.delcon[0]),
            (8, t.point.delcon[1]),
            (9, t.point.delcon[2]),
        ] {
            assert_eq!(v[k].to_bits(), want.to_bits(), "{k} {:?}", row.values);
        }
        let deg = t.point.alpha.to_degrees();
        assert!((v[6] - deg).abs() <= 1e-15 * deg.abs().max(1.0));
        // The trim reaches its targets: the roll and yaw moments in
        // stability axes with AVL's printed signs (its defaults), where the
        // CSV has the geometry's body axes (x aft, z up).
        let (sa, ca) = t.point.alpha.sin_cos();
        let (roll, yaw) = (-v[2], -v[4]);
        let reached = [v[0], roll * ca + yaw * sa, v[3], yaw * ca - roll * sa];
        for ((n, x), want) in names.iter().zip(reached).zip(&row.values) {
            assert!((x - want).abs() < 1e-9, "{n} {:?}: {x}", row.values);
        }
    }
}

/// A parameter at the base case's own target changes nothing, and the
/// other targets stay the base case's.
#[test]
fn the_base_value_gives_the_base_trim() {
    let (_, c) = base("plane", 1);
    let cl = c.conval[5];
    let with = head("plane", 1, &param("CL", &format!("{cl}")), "\"CL\", \"Cm\"");
    let without = head("plane", 1, &param("beta", "0"), "\"CL\", \"Cm\"");
    let with = run("own", &with).unwrap();
    let without = run("own-base", &without).unwrap();
    let cells = |t: &str| {
        let row = t.lines().nth(1).unwrap().to_string();
        row.split_once(',').unwrap().1.to_string()
    };
    assert_eq!(cells(&with), cells(&without));
}

/// The refusals, each with the parameter's line: a target nothing is
/// trimmed to (in a trimmed and in a directly set base case), and one
/// whose variable the sweep sets itself, in either order.
#[test]
fn a_target_without_a_use_is_refused() {
    let none =
        |n: &str| format!("`{n}` is a trim target, but the base run case trims no variable to it");
    let e = run("cy", &head("plane", 1, &param("CY", "0"), "\"CL\"")).unwrap_err();
    assert!(e.ends_with(&format!("line 5: {}", none("CY"))), "{e}");
    // square.run case 1 sets everything directly.
    for n in TARGET_NAMES.map(|(n, _)| n) {
        let e = run("direct", &head("square", 1, &param(n, "0.1"), "\"CL\"")).unwrap_err();
        assert!(e.ends_with(&format!("line 5: {}", none(n))), "{e}");
    }
    let both =
        "`CL` is the trim target of `alpha`, which the sweep sets directly: sweep one of them";
    for (params, line) in [
        ([param("alpha", "1"), param("CL", "0.3")], 9),
        ([param("CL", "0.3"), param("alpha", "1")], 5),
    ] {
        let e = run("both", &head("plane", 1, &params.concat(), "\"CL\"")).unwrap_err();
        assert!(e.ends_with(&format!("line {line}: {both}")), "{e}");
    }
    // Other names keep their message.
    let e = run("cd", &head("plane", 1, &param("CD", "0"), "\"CL\"")).unwrap_err();
    assert!(
        e.ends_with("line 5: `CD` is not a run-case variable, control or design variable"),
        "{e}"
    );
}

/// A target out of reach fails its own point only, and the points to run
/// again name the sweep file's path, not the column.
#[test]
fn an_unreachable_target_fails_its_point() {
    let sweep = head("plane", 1, &param("CL", "0.3, 50"), "\"CL\"");
    let d = folder("far", &sweep);
    let path = d.join("sweep.toml");
    let text = run_sweep_file(&path, AxisOptions::default(), None).unwrap();
    let table = read_sweep_file_csv(&text).unwrap();
    assert!(table.rows[0].result.is_ok());
    let e = table.rows[1].result.as_ref().unwrap_err();
    assert!(e.contains("Cannot trim.  Alpha too large."), "{e}");
    assert_eq!(
        failed_parameters(&path, &text).unwrap(),
        "[[parameter]]\npath = \"CL\"\nvalues = [50]\n"
    );
    let _ = std::fs::remove_dir_all(&d);
}
