//! T1551: derived model values in sweep files. A `[[derived]]` value is
//! set at every point after the parameters, so its rows equal, bit for
//! bit, a zip sweep that sets the same values by hand; bad derived paths
//! and a division by zero name their line.

use std::path::PathBuf;
use volar_aero::exec::{AxisOptions, case_values};
use volar_aero::sweep::{read_sweep_file_csv, run_sweep_file, sweep_file_csv_models_with};
use volar_geom::mesh::Mesh;
use volar_io::sweep::parse_sweep;
use volar_testdata::workspace_root;

fn plane() -> String {
    workspace_root()
        .join("reference/avl-3.52/runs/plane.avl")
        .display()
        .to_string()
}

/// Runs `sweep` from a fresh folder of its own.
fn run(name: &str, sweep: &str) -> Result<String, String> {
    let d: PathBuf = std::env::temp_dir().join(format!(
        "volar-sweep-derived-{name}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("sweep.toml"), sweep).unwrap();
    let out = run_sweep_file(&d.join("sweep.toml"), AxisOptions::default(), None)
        .map_err(|e| e.to_string());
    let _ = std::fs::remove_dir_all(&d);
    out
}

/// `sweep` on plane.avl alone (no run file: a directly set run case),
/// through `sweep_file_csv_models_with`.
fn untrimmed(sweep: &str) -> String {
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-derived-avl-{}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("plane-{:?}.avl", std::thread::current().id()));
    std::fs::copy(runs.join("plane.avl"), &path).unwrap();
    let case = volar_io::case::load(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let mesh = Mesh::from_avl(&case.avl, &runs, false).unwrap();
    let n = case.avl.control_names().len();
    let base = case_values(&case.run, &case.avl.header, n, 0).unwrap();
    let deldes = vec![0.0; case.avl.design_names().len()];
    sweep_file_csv_models_with(
        &parse_sweep(sweep).unwrap(),
        &case.avl,
        &mesh,
        &runs,
        false,
        &base,
        &deldes,
        AxisOptions::default(),
        false,
        &mut |_, _| {},
    )
    .unwrap()
}

/// The rows' cells after the first `skip` (parameter) cells.
fn outputs(text: &str, skip: usize) -> Vec<Vec<String>> {
    text.lines()
        .skip(1)
        .map(|l| l.split(',').skip(skip).map(str::to_string).collect())
        .collect()
}

const ROOTS: [f64; 3] = [0.9, 1.1, 1.37];

fn taper(x: f64) -> f64 {
    0.45 * x + 0.02
}

fn by_hand_sweep(case: &str, columns: &str) -> String {
    let tips: Vec<String> = ROOTS.iter().map(|&x| taper(x).to_string()).collect();
    format!(
        "[sweep]\nmodel = {:?}\n{case}sampling = \"zip\"\n\n\
         [[parameter]]\npath = \"WING.section1.chord\"\nvalues = [0.9, 1.1, 1.37]\n\n\
         [[parameter]]\npath = \"WING.section2.chord\"\nvalues = [{}]\n\n\
         [output]\ncolumns = [{columns}]\n",
        plane(),
        tips.join(", ")
    )
}

fn derived_sweep(case: &str, columns: &str) -> String {
    format!(
        "[sweep]\nmodel = {:?}\n{case}\n\
         [[parameter]]\npath = \"WING.section1.chord\"\nvalues = [0.9, 1.1, 1.37]\n\n\
         [[derived]]\npath = \"WING.section2.chord\"\nexpr = \"0.45 * WING.section1.chord + 0.02\"\n\n\
         [output]\ncolumns = [{columns}]\n",
        plane()
    )
}

#[test]
fn a_derived_chord_equals_setting_it_by_hand() {
    let columns = "\"CL\", \"CD\", \"Cm\", \"CLa\", \"Cma\", \"Cnr\"";
    let got = untrimmed(&derived_sweep("", columns));
    let want = untrimmed(&by_hand_sweep("", columns));
    let table = read_sweep_file_csv(&got).unwrap();
    // T1602: the derived chord has its column, so the whole text is the
    // hand-written sweep's, byte for byte.
    assert_eq!(
        table.parameters,
        ["WING.section1.chord", "WING.section2.chord"]
    );
    assert_eq!(got, want);
    for (row, &root) in table.rows.iter().zip(&ROOTS) {
        assert_eq!(row.values[0].to_bits(), root.to_bits());
        assert_eq!(row.values[1].to_bits(), taper(root).to_bits());
    }
    assert!(!got.contains("trim("), "{got}");
    assert_eq!(got.lines().count(), 1 + ROOTS.len());
    // The derived chord changes the forces (it is really set): the same
    // root chords with the tip left alone give other CL values.
    let root_only = derived_sweep("", columns).replace(
        "[[derived]]\npath = \"WING.section2.chord\"\nexpr = \"0.45 * WING.section1.chord + 0.02\"\n",
        "",
    );
    assert!(!root_only.contains("derived"));
    let cl_after = |text: &str, skip| -> Vec<String> {
        outputs(text, skip)
            .into_iter()
            .map(|r| r[0].clone())
            .collect()
    };
    let (a, b) = (cl_after(&got, 2), cl_after(&untrimmed(&root_only), 1));
    assert!(a.iter().zip(&b).all(|(x, y)| x != y), "{a:?} {b:?}");
}

#[test]
fn a_trimmed_sweep_sets_derived_values_too() {
    let columns = "\"CL\", \"CD\", \"Cm\"";
    let got = run("trim", &derived_sweep("case = 1\n", columns)).unwrap();
    let want = run("trim-hand", &by_hand_sweep("case = 1\n", columns)).unwrap();
    assert!(got.lines().next().unwrap().contains("trim(alpha)"), "{got}");
    assert_eq!(got, want);
}

#[test]
fn bad_derived_values_name_their_line() {
    let base = |derived: &str| {
        format!(
            "[sweep]\nmodel = {:?}\n\n[[parameter]]\npath = \"Sref\"\nvalues = [12, 0]\n\n{derived}",
            plane()
        )
    };
    // A path the file has no value for.
    assert_eq!(
        run(
            "unknown",
            &base("[[derived]]\npath = \"WING.section9.chord\"\nexpr = \"1\"\n")
        )
        .unwrap_err(),
        "line 8: `WING.section9.chord`: SURFACE WING has sections 1 to 2"
    );
    // A run-case name is not a model value.
    assert_eq!(
        run(
            "runcase",
            &base("[[derived]]\npath = \"alpha\"\nexpr = \"Sref\"\n")
        )
        .unwrap_err(),
        "line 8: derived path `alpha` must be a model value, not a run-case, control or design variable"
    );
    // Sref = 0 at the second point divides by zero.
    assert_eq!(
        run(
            "zero",
            &base("[[derived]]\npath = \"Bref\"\nexpr = \"10 / Sref\"\n")
        )
        .unwrap_err(),
        "line 8: `expr` of `Bref` divides by zero"
    );
}

/// T1602: the failed rows of a sweep with derived values are found and
/// solved again; a CSV whose derived column is another expression's, or
/// missing, is refused.
#[test]
fn a_csv_with_derived_columns_is_rerun() {
    use volar_aero::sweep::{failed_parameters, rerun_failed_csv};
    let sweep = derived_sweep("", "\"CL\", \"CD\"");
    let d = std::env::temp_dir().join(format!(
        "volar-sweep-derived-rerun-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("sweep.toml");
    std::fs::write(&path, &sweep).unwrap();
    let whole = volar_aero::sweep::run_sweep_file(&path, AxisOptions::default(), None).unwrap();
    let mut lines: Vec<String> = whole.lines().map(str::to_string).collect();
    let cells: Vec<&str> = lines[2].split(',').collect();
    let empty = ",".repeat(cells.len() - 3);
    lines[2] = format!("{},{}{empty},lost", cells[0], cells[1]);
    let broken = lines.join("\n") + "\n";
    let rerun = |csv: &str| {
        rerun_failed_csv(&path, csv, AxisOptions::default(), None, &mut |_, _| {})
            .map_err(|e| e.to_string())
    };
    assert_eq!(rerun(&broken).unwrap(), whole);
    assert_eq!(
        failed_parameters(&path, &broken).unwrap(),
        "[[parameter]]\npath = \"WING.section1.chord\"\nvalues = [1.1]\n"
    );
    std::fs::write(&path, sweep.replace("+ 0.02", "+ 0.03")).unwrap();
    let e = rerun(&broken).unwrap_err();
    assert!(e.contains("row 1 is not the sweep file's point 1"), "{e}");
    let without = &sweep[..sweep.find("[[derived]]").unwrap()];
    std::fs::write(
        &path,
        format!("{without}[output]\ncolumns = [\"CL\", \"CD\"]\n"),
    )
    .unwrap();
    let e = rerun(&broken).unwrap_err();
    assert!(
        e.contains(
            "its parameter columns (WING.section1.chord, WING.section2.chord) are not the sweep file's (WING.section1.chord)"
        ),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&d);
}
