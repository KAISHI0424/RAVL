//! T798: sweep files with model paths (`sweep_file_csv_models_with`,
//! `run_sweep_file`): the points grouped by geometry, each group's file
//! edited by path, meshed and solved; every row equals `sweep_file_csv`
//! on that group's edited file and mesh, bit for bit, exact and fast.

use std::path::{Path, PathBuf};
use volar_aero::exec::{AxisOptions, case_values};
use volar_aero::sweep::{
    SweepFileError, run_sweep_file, sweep_file_csv, sweep_file_csv_models_with,
};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl, set_model_value};
use volar_io::case::load;
use volar_io::sweep::parse_sweep;

fn runs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/avl-3.52/runs")
}

struct Case {
    avl: AvlFile,
    mesh: Mesh,
    base: volar_aero::exec::CaseValues,
}

/// plane.avl alone (plane.run's cases are trimmed), as AVL starts on it
/// without a run file.
fn plane() -> Case {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-geometry-{}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("plane-{:?}.avl", std::thread::current().id()));
    std::fs::copy(runs().join("plane.avl"), &path).unwrap();
    let case = load(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let mesh = Mesh::from_avl(&case.avl, &runs(), false).unwrap();
    let n = case.avl.control_names().len();
    let base = case_values(&case.run, &case.avl.header, n, 0).unwrap();
    Case {
        avl: case.avl,
        mesh,
        base,
    }
}

fn csv(c: &Case, sweep: &str, fast: bool) -> Result<String, SweepFileError> {
    let s = parse_sweep(sweep).unwrap();
    let deldes = vec![0.0; c.avl.design_names().len()];
    sweep_file_csv_models_with(
        &s,
        &c.avl,
        &c.mesh,
        &runs(),
        false,
        &c.base,
        &deldes,
        AxisOptions::default(),
        fast,
        &mut |_, _| {},
    )
}

/// The rows of `sweep_file_csv` on `c`'s file with `edits` set by path,
/// for a sweep of `run_params` only.
fn reference_rows(c: &Case, edits: &[(&str, f64)], run_params: &str, fast: bool) -> Vec<String> {
    let mut avl = c.avl.clone();
    for (p, v) in edits {
        set_model_value(&mut avl, p, *v).unwrap();
    }
    let mesh = Mesh::from_avl(&avl, &runs(), false).unwrap();
    let s = parse_sweep(&format!("[sweep]\nmodel = \"plane.avl\"\n{run_params}")).unwrap();
    let deldes = vec![0.0; avl.design_names().len()];
    let text = sweep_file_csv(
        &s,
        &avl,
        &mesh,
        &c.base,
        &deldes,
        AxisOptions::default(),
        fast,
    )
    .unwrap();
    text.lines().skip(1).map(str::to_string).collect()
}

const SWEEP: &str = r#"[sweep]
model = "plane.avl"

[[parameter]]
path = "alpha"
values = [0, 3]

[[parameter]]
path = "WING.section2.chord"
values = [0.6, 0.7, 0.55]

[[parameter]]
path = "Sref"
values = [12, 14]

[output]
columns = ["CL", "CD", "Cm", "CLa", "Cma"]
"#;

#[test]
fn every_row_equals_the_edited_files_own_sweep() {
    let c = plane();
    for fast in [false, true] {
        let text = csv(&c, SWEEP, fast).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "alpha,WING.section2.chord,Sref,CL,CD,Cm,CLa,Cma,error"
        );
        assert_eq!(lines.len(), 1 + 12);
        let run = "[[parameter]]\npath = \"alpha\"\nvalues = [0, 3]\n\
                   [output]\ncolumns = [\"CL\", \"CD\", \"Cm\", \"CLa\", \"Cma\"]\n";
        // Factorial order: alpha outermost, Sref fastest.
        for (a, alpha) in ["0", "3"].into_iter().enumerate() {
            for (k, chord) in ["0.6", "0.7", "0.55"].into_iter().enumerate() {
                for (m, sref) in ["12", "14"].into_iter().enumerate() {
                    let edits = [
                        ("WING.section2.chord", chord.parse().unwrap()),
                        ("Sref", sref.parse().unwrap()),
                    ];
                    let want = &reference_rows(&c, &edits, run, fast)[a];
                    let (_, outputs) = want.split_once(',').unwrap();
                    let row = lines[1 + a * 6 + k * 2 + m];
                    assert_eq!(
                        row,
                        format!("{alpha},{chord},{sref},{outputs}"),
                        "fast {fast}"
                    );
                    assert!(row.ends_with(','), "{row}");
                }
            }
        }
    }
}

#[test]
fn the_geometry_changes_the_forces() {
    let c = plane();
    let text = csv(&c, SWEEP, false).unwrap();
    let cl: Vec<f64> = text
        .lines()
        .skip(1)
        .map(|l| l.split(',').nth(3).unwrap().parse().unwrap())
        .collect();
    // At alpha 3: a smaller tip chord gives less lift per Sref; Sref 14
    // gives 12/14 of Sref 12's CL.
    assert!(cl[6] < cl[8] && cl[10] < cl[6], "{cl:?}");
    assert!((cl[7] / cl[6] - 12.0 / 14.0).abs() < 1e-12, "{cl:?}");
}

#[test]
fn without_model_paths_the_text_is_sweep_file_csv() {
    let c = plane();
    let sweep = "[sweep]\nmodel = \"plane.avl\"\n[[parameter]]\npath = \"alpha\"\nvalues = [0, 2]\n\
                 [[parameter]]\npath = \"Mach\"\nvalues = [0, 0.3]\n";
    let s = parse_sweep(sweep).unwrap();
    let want = sweep_file_csv(
        &s,
        &c.avl,
        &c.mesh,
        &c.base,
        &[],
        AxisOptions::default(),
        false,
    )
    .unwrap();
    // `Mach` stays the run case's (RUN_CASE_NAMES first), not the header's.
    assert_eq!(csv(&c, sweep, false).unwrap(), want);
}

#[test]
fn bad_model_paths_name_their_line() {
    let c = plane();
    let sweep = "[sweep]\nmodel = \"plane.avl\"\n\n[[parameter]]\npath = \"alpha\"\nvalues = [0]\n\n\
                 [[parameter]]\npath = \"WING.section9.chord\"\nvalues = [1]\n";
    assert_eq!(
        csv(&c, sweep, false).unwrap_err().to_string(),
        "line 8: `WING.section9.chord`: SURFACE WING has sections 1 to 2"
    );
    // A run-case name is still checked before any geometry is built.
    let sweep = "[sweep]\nmodel = \"plane.avl\"\n[[parameter]]\npath = \"flap\"\nvalues = [0]\n\
                 [[parameter]]\npath = \"Sref\"\nvalues = [1]\n";
    assert_eq!(
        csv(&c, sweep, false).unwrap_err().to_string(),
        "line 3: `flap` is not a run-case variable, control or design variable"
    );
}

/// A geometry AVL can't build gives its rows `geometry: <message>`; the
/// other groups solve.
#[test]
fn a_geometry_that_fails_gives_its_rows_the_error() {
    let src = "Three sections\n0.0\n0 0 0\n4 1 4\n0 0 0\nSURFACE\nW\n2 1.0 4 0.0\n\
               SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nSECTION\n0 2 0 1 0\n";
    let avl = parse_avl(src).unwrap();
    let dir = std::env::temp_dir();
    let mesh = Mesh::from_avl(&avl, &dir, false).unwrap();
    let base = volar_aero::exec::CaseValues {
        alpha: 2.0,
        beta: 0.0,
        pb2v: 0.0,
        qc2v: 0.0,
        rb2v: 0.0,
        controls: Vec::new(),
        mach: 0.0,
        cdo: 0.0,
        xyz_ref: [0.0; 3],
    };
    let sweep = parse_sweep(
        "[sweep]\nmodel = \"w.avl\"\n[[parameter]]\npath = \"W.section2.yle\"\nvalues = [1, 0.01]\n\
         [output]\ncolumns = [\"CL\"]\n",
    )
    .unwrap();
    let text = sweep_file_csv_models_with(
        &sweep,
        &avl,
        &mesh,
        &dir,
        false,
        &base,
        &[],
        AxisOptions::default(),
        false,
        &mut |_, _| {},
    )
    .unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "W.section2.yle,CL,error");
    assert!(
        lines[1].starts_with("1,") && lines[1].ends_with(','),
        "{text}"
    );
    assert_eq!(
        lines[2],
        "0.01,,geometry: surface 'W': Nspanwise 4 is too few for its sections; AVL 3.52 prints \
         \"*** Cannot adjust spanwise spacing at section  2, on surface W *** Insufficient \
         number of spanwise vortices to work with\" and stops"
    );
    assert_eq!(lines.len(), 3);
}

/// Progress counts every row once and ends at the total.
#[test]
fn progress_reaches_the_total() {
    let c = plane();
    let s = parse_sweep(SWEEP).unwrap();
    let mut calls = Vec::new();
    sweep_file_csv_models_with(
        &s,
        &c.avl,
        &c.mesh,
        &runs(),
        false,
        &c.base,
        &[],
        AxisOptions::default(),
        false,
        &mut |d, t| calls.push((d, t)),
    )
    .unwrap();
    assert_eq!(calls.last(), Some(&(12, 12)));
    assert!(calls.windows(2).all(|w| w[0].0 < w[1].0), "{calls:?}");
}

/// `run_sweep_file` takes model paths: a sweep file next to a copy of
/// plane.avl.
#[test]
fn run_sweep_file_sweeps_the_geometry() {
    let c = plane();
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-geometry-run-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(runs().join("plane.avl"), dir.join("plane.avl")).unwrap();
    std::fs::write(dir.join("s.toml"), SWEEP).unwrap();
    let got = run_sweep_file(&dir.join("s.toml"), AxisOptions::default(), Some(false)).unwrap();
    assert_eq!(got, csv(&c, SWEEP, false).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}
