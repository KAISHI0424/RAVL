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

/// T1559: `sensitivity_steps` are the steps of `sensitivities`; with
/// `sensitivity_tol` the cells are `estimated_sensitivities`' from those
/// steps (or the default ones), and each path gets an `error(PATH)` column,
/// its largest error bound over the output's scale. All bit for bit.
#[test]
fn chosen_steps_and_a_tolerance() {
    use volar_aero::geomsens::estimated_sensitivities;
    use volar_aero::sweep::sensitivity_error_column;
    let head = "[sweep]\nmodel = \"plane.avl\"\n[[parameter]]\npath = \"alpha\"\nvalues = [0, 3]\n\
                [output]\ncolumns = [\"CL\", \"Cma\"]\n\
                sensitivities = [\"Sref\", \"WING.section2.chord\"]\n";
    let names = ["Sref", "WING.section2.chord"];
    let (avl, _, base) = plane();
    let mut seen = Vec::new();
    for (steps, tol) in [
        (Some([0.5, 0.02]), None),
        (None, Some(1e-4)),
        (Some([0.5, 0.02]), Some(1e-4)),
        // Never reached: the best step tried, its error above it.
        (Some([0.5, 0.02]), Some(1e-15)),
    ] {
        let mut text = head.to_string();
        if let Some([a, b]) = steps {
            text += &format!("sensitivity_steps = [{a}, {b}]\n");
        }
        if let Some(t) = tol {
            text += &format!("sensitivity_tol = {t:?}\n");
        }
        let out = csv(&text).unwrap();
        let table = read_sweep_file_csv(&out).unwrap();
        assert_eq!(table.parameters, ["alpha"]);
        let mut want_names = vec!["CL".to_string(), "Cma".to_string()];
        for n in names {
            want_names.extend(["CL", "Cma"].map(|c| sensitivity_column(c, n)));
            want_names.extend(tol.map(|_| format!("error({n})")));
        }
        assert_eq!(table.outputs, want_names);
        assert_eq!(
            sensitivity_error_column(names[1]),
            "error(WING.section2.chord)"
        );
        let paths: Vec<(String, Option<f64>)> = names
            .iter()
            .enumerate()
            .map(|(k, n)| ((*n).to_string(), steps.map(|s| s[k])))
            .collect();
        for row in &table.rows {
            let mut state = base.clone();
            state.alpha = row.values[0];
            let mut want = Vec::new();
            let axes = AxisOptions::default();
            if let Some(tol) = tol {
                for e in estimated_sensitivities(
                    &avl,
                    &runs(),
                    false,
                    &state,
                    &[],
                    &paths,
                    tol,
                    axes,
                    false,
                )
                .unwrap()
                {
                    let d = e.sensitivity.derivatives.unwrap();
                    want.extend([d[0], d[OUTPUTS.len() + 5], e.relative_error]);
                    // The bound the control stopped at, from the bounds.
                    assert_eq!(e.relative_error <= tol, tol > 1e-10, "{}", e.relative_error);
                    let least = (0..d.len()).fold(0.0f64, |m, k| m.max(e.error[k]));
                    assert!(e.relative_error > 0.0 && e.relative_error <= least * 1e3);
                }
            } else {
                for s in
                    sensitivities(&avl, &runs(), false, &state, &[], &paths, axes, false).unwrap()
                {
                    let d = s.derivatives.unwrap();
                    want.extend([d[0], d[OUTPUTS.len() + 5]]);
                }
            }
            let got = &row.result.as_ref().unwrap()[2..];
            assert_eq!(got.len(), want.len());
            for (g, w) in got.iter().zip(&want) {
                assert_eq!(g.to_bits(), w.to_bits(), "{steps:?} {tol:?}: {g} {w}");
            }
        }
        seen.push(out);
    }
    // The steps and the tolerance do change the cells.
    seen.push(csv(head).unwrap());
    for i in 0..seen.len() {
        for j in 0..i {
            assert_ne!(seen[i], seen[j], "{i} {j}");
        }
    }
}

/// T1559: a path whose side has no geometry leaves its error cell empty
/// with its derivatives, on a row that is solved; the other path's stay.
#[test]
fn a_failed_side_leaves_the_error_cell_empty() {
    let dir = std::env::temp_dir().join(format!("volar-senserr-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let model = "Three sections\n0.0\n0 0 0\n4 1 4\n0 0 0\nSURFACE\nW\n2 1.0 4 0.0\n\
                 SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nSECTION\n0 2 0 1 0\n";
    std::fs::write(dir.join("w.avl"), model).unwrap();
    let sweep = "[sweep]\nmodel = \"w.avl\"\n[[parameter]]\npath = \"alpha\"\nvalues = [2]\n\
                 [output]\ncolumns = [\"CL\", \"CD\"]\n\
                 sensitivities = [\"W.section2.yle\", \"W.section2.chord\"]\n\
                 sensitivity_steps = [0.99, 1e-4]\nsensitivity_tol = 1e-3\n";
    std::fs::write(dir.join("sweep.toml"), sweep).unwrap();
    let axes = AxisOptions::default();
    let out = volar_aero::sweep::run_sweep_file(&dir.join("sweep.toml"), axes, None).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "alpha,CL,CD,d(CL)/d(W.section2.yle),d(CD)/d(W.section2.yle),error(W.section2.yle),\
         d(CL)/d(W.section2.chord),d(CD)/d(W.section2.chord),error(W.section2.chord),error"
    );
    let cells: Vec<&str> = lines[1].split(',').collect();
    assert_eq!(cells.len(), 10);
    assert_eq!(cells[3..6], ["", "", ""]);
    let error: f64 = cells[8].parse().unwrap();
    assert!(error > 0.0 && error <= 1e-3, "{error}");
    assert!(cells[6].parse::<f64>().unwrap() > 1e-3, "{}", cells[6]);
    assert_eq!(cells[9], "");
    // T2606: it reads back, those three without a number, and the summary
    // counts them as missing.
    let table = read_sweep_file_csv(&out).unwrap();
    let row = table.rows[0].result.as_ref().unwrap();
    for (k, v) in row.iter().enumerate() {
        let cell = cells[1 + k];
        assert_eq!(v.is_nan(), (2..5).contains(&k), "{k}: {v}");
        assert!(cell.is_empty() || cell.parse::<f64>().unwrap().to_bits() == v.to_bits());
    }
    let summary = volar_aero::sweep::sweep_summary(&out).unwrap();
    assert_eq!((summary.solved, summary.failed), (1, 0));
    let missing: Vec<usize> = summary.columns.iter().map(|c| c.missing).collect();
    assert_eq!(missing, [0, 0, 1, 1, 1, 0, 0, 0]);
    assert_eq!(summary.columns[2].least, None);
}

/// T2606: only a sensitivity's cell may be empty in a solved row.
#[test]
fn an_empty_output_cell_is_still_refused() {
    let head = "alpha,CL,trim(alpha),d(CL)/d(Sref),d(trim(alpha))/d(Sref),error(Sref),error\n";
    let read = |row: &str| read_sweep_file_csv(&format!("{head}{row}\n"));
    let v = read("0,1,2,,,,").unwrap().rows[0].result.clone().unwrap();
    assert_eq!(v[..2], [1.0, 2.0]);
    assert!(v[2..].iter().all(|x| x.is_nan()), "{v:?}");
    for (row, want) in [
        ("0,,2,3,4,5,", "line 2: not a number: ''"),
        ("0,1,,3,4,5,", "line 2: not a number: ''"),
        (",1,2,3,4,5,", "line 2: not a number: ''"),
        ("0,1,2, ,4,5,", "line 2: not a number: ' '"),
        ("0,1,2,x,4,5,", "line 2: not a number: 'x'"),
        ("0,1,2,,,", "line 2: 6 fields, expected 7"),
        ("0,,,3,,,failed", "line 2: a failed row with output values"),
    ] {
        assert_eq!(read(row).unwrap_err().to_string(), want, "{row}");
    }
}
