//! T1553: a sweep whose base run case needs trim (plane.run case 1:
//! alpha -> CL, aileron -> Cl, elevator -> Cm, rudder -> Cn) trims every
//! point with EXEC as `volar trim` does (`volar_aero::exec::exec` from a
//! fresh session's state, the bodies about the case's reference point),
//! bit for bit, with the Newton step count and the trimmed variables;
//! a point whose trim fails carries AVL's message.

use std::path::PathBuf;
use volar_aero::exec::{
    AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, case_constraints, exec,
};
use volar_aero::sweep::{read_sweep_file_csv, run_sweep_file};
use volar_testdata::workspace_root;

fn plane() -> PathBuf {
    workspace_root().join("reference/avl-3.52/runs/plane.avl")
}

/// A fresh folder holding `sweep` as sweep.toml (the model named by its
/// absolute path).
fn folder(name: &str, sweep: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-sweep-trimmed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("sweep.toml"), sweep).unwrap();
    d
}

fn head(params: &str, columns: &str) -> String {
    format!(
        "[sweep]\nmodel = {:?}\ncase = 1\n\n{params}\n[output]\ncolumns = [{columns}]\n",
        plane().display().to_string()
    )
}

/// The base constraints of plane.run case 1.
fn base() -> (volar_io::case::Case, RunConstraints) {
    let p = plane();
    let case = volar_io::case::load_with(
        &p,
        &volar_io::case::companion_path(&p, "mass"),
        &volar_io::case::companion_path(&p, "run"),
    )
    .unwrap();
    let n = case.avl.control_names().len();
    let c = case_constraints(&case.run, &case.avl.header, n, 0).unwrap();
    (case, c)
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
}

#[test]
fn every_point_is_trimmed_as_volar_trim_does() {
    let sweep = head(
        "[[parameter]]\npath = \"Sref\"\nvalues = [12, 1200]\n\n\
         [[parameter]]\npath = \"beta\"\nvalues = [0, 2]\n\n\
         [[parameter]]\npath = \"Mach\"\nvalues = [0, 0.3]\n",
        "\"CL\", \"CD\", \"Cl\", \"Cm\", \"Cn\", \"CLa\"",
    );
    let d = folder("all", &sweep);
    let text = run_sweep_file(&d.join("sweep.toml"), AxisOptions::default(), None).unwrap();
    let table = read_sweep_file_csv(&text).unwrap();
    assert_eq!(table.parameters, ["Sref", "beta", "Mach"]);
    assert_eq!(
        table.outputs,
        [
            "CL",
            "CD",
            "Cl",
            "Cm",
            "Cn",
            "CLa",
            "iterations",
            "trim(alpha)",
            "trim(aileron)",
            "trim(elevator)",
            "trim(rudder)"
        ]
    );
    assert_eq!(table.rows.len(), 8);
    let (case, c0) = base();
    let dir = plane().parent().unwrap().to_path_buf();
    let mut failed = 0;
    for row in &table.rows {
        let [sref, beta, mach] = row.values[..] else {
            panic!()
        };
        let mut file = case.avl.clone();
        volar_io::avl::set_model_value(&mut file, "Sref", sref).unwrap();
        let mesh = volar_geom::mesh::Mesh::from_avl(&file, &dir, false).unwrap();
        let mut c = c0.clone();
        c.conval[1] = beta; // beta's own constraint
        c.mach = mach;
        let start = Session::new().start(&c, mesh.n_controls);
        let want = exec(
            &file,
            &mesh,
            &c.icon,
            &c.conval,
            &start,
            &[],
            TRIM_ITERATIONS,
            AxisOptions::default(),
            c.xyz_ref,
        );
        match (&row.result, want) {
            (Ok(v), Ok(t)) => {
                let l = &t.solution.totals.loads;
                assert_eq!(v[0].to_bits(), l.cl.to_bits());
                assert_eq!(v[1].to_bits(), l.cd.to_bits());
                assert_eq!(v[2].to_bits(), l.cm.x.to_bits());
                assert_eq!(v[3].to_bits(), l.cm.y.to_bits());
                assert_eq!(v[4].to_bits(), l.cm.z.to_bits());
                // Trimmed: CL at the run case's 0.39051, moments zero.
                assert!((v[0] - 0.390_510).abs() < 1e-9, "{}", v[0]);
                assert!(v[2].abs() < 1e-9 && v[3].abs() < 1e-9 && v[4].abs() < 1e-9);
                #[allow(clippy::cast_precision_loss)]
                let steps = t.steps.len() as f64;
                assert_eq!(v[6], steps);
                assert!(
                    close(v[7], t.point.alpha.to_degrees()),
                    "{} {}",
                    v[7],
                    t.point.alpha
                );
                for k in 0..3 {
                    assert_eq!(v[8 + k].to_bits(), t.point.delcon[k].to_bits());
                }
            }
            (Err(e), Err(t)) => {
                assert_eq!(e, &t.to_string());
                failed += 1;
            }
            (got, want) => panic!("{row:?}: {got:?} vs {want:?}"),
        }
    }
    // Sref 1200 needs an alpha past the limit: AVL's message.
    assert_eq!(failed, 4);
    for row in table.rows.iter().filter(|r| r.values[0] == 1200.0) {
        let e = row.result.as_ref().unwrap_err();
        assert!(e.starts_with("Cannot trim.  Alpha too large."), "{e}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_parameter_makes_its_variable_direct() {
    // alpha and elevator set directly: only aileron and rudder are
    // trimmed; CL and Cm are whatever those values give.
    let sweep = head(
        "[[parameter]]\npath = \"alpha\"\nvalues = [1, 3]\n\n\
         [[parameter]]\npath = \"elevator\"\nvalues = [-2]\n",
        "\"CL\", \"Cm\"",
    );
    let d = folder("direct", &sweep);
    let text = run_sweep_file(&d.join("sweep.toml"), AxisOptions::default(), None).unwrap();
    assert_eq!(
        text.lines().next(),
        Some("alpha,elevator,CL,Cm,iterations,trim(aileron),trim(rudder),error")
    );
    let table = read_sweep_file_csv(&text).unwrap();
    let (case, c0) = base();
    let dir = plane().parent().unwrap().to_path_buf();
    let mesh = volar_geom::mesh::Mesh::from_avl(&case.avl, &dir, false).unwrap();
    for row in &table.rows {
        let mut c = c0.clone();
        c.icon[0] = 1; // alpha -> alpha
        c.conval[0] = row.values[0];
        let elevator = 5 + 1; // the second control
        c.icon[elevator] = 10 + 2;
        c.conval[10 + 1] = row.values[1];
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
        assert_eq!(v[0].to_bits(), t.solution.totals.loads.cl.to_bits());
        assert_eq!(v[1].to_bits(), t.solution.totals.loads.cm.y.to_bits());
        assert_eq!(t.point.delcon[1], -2.0);
        assert!(close(t.point.alpha.to_degrees(), row.values[0]));
        assert_eq!(v[3].to_bits(), t.point.delcon[0].to_bits());
        assert_eq!(v[4].to_bits(), t.point.delcon[2].to_bits());
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sensitivities_of_a_trimmed_sweep_are_refused() {
    let sweep = head("[[parameter]]\npath = \"beta\"\nvalues = [0]\n", "\"CL\"")
        .replace("columns = [", "sensitivities = [\"Sref\"]\ncolumns = [");
    let d = folder("sens", &sweep);
    let e = run_sweep_file(&d.join("sweep.toml"), AxisOptions::default(), None).unwrap_err();
    assert!(
        e.to_string().ends_with(
            "sensitivity path `Sref` needs a directly set base run case; a trimmed sweep has none yet"
        ),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&d);
}
