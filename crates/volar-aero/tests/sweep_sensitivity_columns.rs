//! T804: sensitivity columns in the sweep output (`[output]`
//! `sensitivities`): `d(COLUMN)/d(PATH)` after the outputs, each cell
//! `geomsens::sensitivities` of that row's edited file at that row's
//! state, bit for bit; the outputs unchanged; the reader takes them back.
//! The whole CSV is a snapshot (pinned with glibc's math;
//! `VOLAR_UPDATE_SNAPSHOTS=1` rewrites it).

use std::path::{Path, PathBuf};
use volar_aero::exec::{AxisOptions, CaseValues, case_values};
use volar_aero::geomsens::sensitivities;
use volar_aero::sweep::{
    OUTPUTS, SweepFileError, read_sweep_file_csv, sensitivity_column, sweep_file_csv,
    sweep_file_csv_models_with,
};
use volar_geom::mesh::Mesh;
use volar_io::avl::{AvlFile, parse_avl, set_model_value};
use volar_io::case::RunFile;
use volar_io::sweep::parse_sweep;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn runs() -> PathBuf {
    root().join("reference/avl-3.52/runs")
}

/// plane.avl without its run file (plane.run's cases trim).
fn plane() -> (AvlFile, Mesh, CaseValues) {
    let avl = parse_avl(&std::fs::read_to_string(runs().join("plane.avl")).unwrap()).unwrap();
    let mesh = Mesh::from_avl(&avl, &runs(), false).unwrap();
    let n = avl.control_names().len();
    let base = case_values(&RunFile::Missing, &avl.header, n, 0).unwrap();
    (avl, mesh, base)
}

fn csv(text: &str) -> Result<String, SweepFileError> {
    let (avl, mesh, base) = plane();
    sweep_file_csv_models_with(
        &parse_sweep(text).unwrap(),
        &avl,
        &mesh,
        &runs(),
        false,
        &base,
        &[],
        AxisOptions::default(),
        false,
        &mut |_, _| {},
    )
}

const SWEEP: &str = "[sweep]\nmodel = \"plane.avl\"\n\n\
[[parameter]]\npath = \"alpha\"\nvalues = [0, 3]\n\n\
[[parameter]]\npath = \"WING.section2.chord\"\nvalues = [0.6, 0.7]\n\n\
[output]\ncolumns = [\"CL\", \"Cm\", \"Cma\"]\nsensitivities = [\"Sref\", \"WING.angle\"]\n";

#[test]
fn cells_equal_geomsens_at_each_row() {
    let text = csv(SWEEP).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "alpha,WING.section2.chord,CL,Cm,Cma,d(CL)/d(Sref),d(Cm)/d(Sref),d(Cma)/d(Sref),\
         d(CL)/d(WING.angle),d(Cm)/d(WING.angle),d(Cma)/d(WING.angle),error"
    );
    assert_eq!(lines.len(), 5);
    // The outputs are the sweep's without sensitivities, bit for bit.
    let plain = csv(&SWEEP.replace("sensitivities = [\"Sref\", \"WING.angle\"]\n", "")).unwrap();
    let (avl, _, base) = plane();
    let paths = vec![("Sref".to_string(), None), ("WING.angle".to_string(), None)];
    let col = |name: &str| OUTPUTS.iter().position(|o| *o == name);
    for (k, (line, plain)) in lines[1..].iter().zip(plain.lines().skip(1)).enumerate() {
        let cells: Vec<&str> = line.split(',').collect();
        let p: Vec<&str> = plain.split(',').collect();
        assert_eq!(cells[..5], p[..5], "row {k}");
        assert_eq!(cells.len(), 12);
        assert_eq!(cells[11], "");
        // geomsens on the row's edited file at the row's state.
        let alpha: f64 = cells[0].parse().unwrap();
        let chord: f64 = cells[1].parse().unwrap();
        let mut f = avl.clone();
        set_model_value(&mut f, "WING.section2.chord", chord).unwrap();
        let mut state = base.clone();
        state.alpha = alpha;
        let s = sensitivities(
            &f,
            &runs(),
            false,
            &state,
            &[],
            &paths,
            AxisOptions::default(),
            false,
        )
        .unwrap();
        for (j, sens) in s.iter().enumerate() {
            let d = sens.derivatives.as_ref().unwrap();
            let want = [
                d[col("CL").unwrap()],
                d[col("Cm").unwrap()],
                d[OUTPUTS.len() + 5],
            ];
            for (i, w) in want.iter().enumerate() {
                assert_eq!(
                    cells[5 + 3 * j + i],
                    w.to_string(),
                    "row {k} path {j} col {i}"
                );
            }
        }
        // d(CL)/d(Sref) = -CL/Sref.
        let cl: f64 = cells[2].parse().unwrap();
        let dcl: f64 = cells[5].parse().unwrap();
        assert!(
            (dcl + cl / 12.0).abs() <= 1e-8 * cl.abs().max(1e-3),
            "{dcl} {cl}"
        );
    }
}

#[test]
fn read_back_as_outputs() {
    let text = csv(SWEEP).unwrap();
    let t = read_sweep_file_csv(&text).unwrap();
    assert_eq!(t.parameters, ["alpha", "WING.section2.chord"]);
    assert_eq!(t.outputs.len(), 3 + 6);
    assert_eq!(t.outputs[3], sensitivity_column("CL", "Sref"));
    assert_eq!(
        sensitivity_column("Cma", "Fuse pod.translate_x"),
        "d(Cma)/d(Fuse pod.translate_x)"
    );
    assert_eq!(t.rows.len(), 4);
    // A name that only looks like one is not an output.
    let bad = "alpha,d(XX)/d(Sref),error\n0,1,\n";
    assert!(read_sweep_file_csv(bad).is_err());
}

#[test]
fn snapshot() {
    let text = csv(SWEEP).unwrap();
    let path = root().join("tests/data/sweepsens/plane.csv");
    if std::env::var_os("VOLAR_UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
    }
    let want = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    if volar_testdata::GLIBC_MATH {
        assert_eq!(text, want);
    } else {
        // Off glibc: the header and the layout.
        assert_eq!(text.lines().next(), want.lines().next());
        assert_eq!(text.lines().count(), want.lines().count());
    }
}

/// Without model parameters the run-case sweep gets the columns too, its
/// outputs unchanged; `sweep_file_csv` (no model folder) refuses them.
#[test]
fn run_case_sweeps_and_refusals() {
    let s = "[sweep]\nmodel = \"plane.avl\"\n[[parameter]]\npath = \"alpha\"\nvalues = [1, 2]\n\
             [output]\ncolumns = [\"CL\"]\nsensitivities = [\"Bref\"]\n";
    let text = csv(s).unwrap();
    assert!(text.starts_with("alpha,CL,d(CL)/d(Bref),error\n"), "{text}");
    let (avl, mesh, base) = plane();
    let plain = sweep_file_csv(
        &parse_sweep(&s.replace("sensitivities = [\"Bref\"]\n", "")).unwrap(),
        &avl,
        &mesh,
        &base,
        &[],
        AxisOptions::default(),
        false,
    )
    .unwrap();
    for (a, b) in text.lines().skip(1).zip(plain.lines().skip(1)) {
        let a: Vec<&str> = a.split(',').collect();
        let b: Vec<&str> = b.split(',').collect();
        assert_eq!(a[..2], b[..2]);
    }
    let e = sweep_file_csv(
        &parse_sweep(s).unwrap(),
        &avl,
        &mesh,
        &base,
        &[],
        AxisOptions::default(),
        false,
    )
    .unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 8: sensitivity path `Bref` needs the model's folder (sweep_file_csv_models_with)"
    );
    let bad = s.replace("\"Bref\"", "\"WING.section5.chord\"");
    assert_eq!(
        csv(&bad).unwrap_err().to_string(),
        "line 8: `WING.section5.chord`: SURFACE WING has sections 1 to 2"
    );
}
