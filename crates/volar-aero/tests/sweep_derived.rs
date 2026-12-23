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
    let d: PathBuf =
        std::env::temp_dir().join(format!("volar-sweep-derived-{name}-{}", std::process::id()));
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
    let dir = std::env::temp_dir().join(format!("volar-sweep-derived-avl-{}", std::process::id()));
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
    assert_eq!(table.parameters, ["WING.section1.chord"]);
    assert!(!got.contains("trim("), "{got}");
    assert_eq!(got.lines().count(), 1 + ROOTS.len());
    assert_eq!(outputs(&got, 1), outputs(&want, 2));
    // The derived chord changes the forces (it is really set): the same
    // root chords with the tip left alone give other CL values.
    let root_only = derived_sweep("", columns).replace(
        "[[derived]]\npath = \"WING.section2.chord\"\nexpr = \"0.45 * WING.section1.chord + 0.02\"\n",
        "",
    );
    assert!(!root_only.contains("derived"));
    let cl = |text: &str| -> Vec<String> {
        outputs(text, 1).into_iter().map(|r| r[0].clone()).collect()
    };
    let (a, b) = (cl(&got), cl(&untrimmed(&root_only)));
    assert!(a.iter().zip(&b).all(|(x, y)| x != y), "{a:?} {b:?}");
}

#[test]
fn a_trimmed_sweep_sets_derived_values_too() {
    let columns = "\"CL\", \"CD\", \"Cm\"";
    let got = run("trim", &derived_sweep("case = 1\n", columns)).unwrap();
    let want = run("trim-hand", &by_hand_sweep("case = 1\n", columns)).unwrap();
    assert!(got.lines().next().unwrap().contains("trim(alpha)"), "{got}");
    assert_eq!(outputs(&got, 1), outputs(&want, 2));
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
