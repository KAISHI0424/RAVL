//! T1285: run-case sweeps against AVL. For every run case with an FT
//! reference output (T1285 took the multi-case samples bd, bd2, bdc,
//! supra, supra0, suprad; T1563 every sample, 89 cases), a sweep file
//! whose base is that case (its Mach number, reference point and `CDo`)
//! and whose one zipped point sets the state AVL printed in the case's FT
//! output (alpha, beta, the stability-axis rates, Mach, every deflection)
//! goes through `run_sweep_file` with fresh solves (a trimmed case has
//! every variable set by the point, so EXEC solves the state once). Its
//! CL, CD and Cm equal AVL's `ft-N.txt` totals to 1e-13 of the largest of
//! them (the task asks 1e-10; the worst measured is 3e-14). (AVL's
//! session keeps the first case's body setup in bd2's and bdc's later
//! cases; it moves only the bodies' rate terms, and the fresh solves
//! still match these totals.)

mod common;

use common::load_case;
use volar_aero::AxisOptions;
use volar_aero::sweep::{read_sweep_file_csv, run_sweep_file};
use volar_testdata::{MrfFile, reference_case, runs_dir};

/// Every sample with FT reference outputs (T1563; T1285 and T1562 began
/// with the multi-case ones: bd, bd2, bdc, supra, supra0, suprad).
fn samples() -> Vec<String> {
    volar_testdata::sample_cases()
        .into_iter()
        .filter(|name| reference_case(name).is_ok_and(|r| !r.forces.is_empty()))
        .collect()
}

/// The sweep file of run case `ir` (from 1) at the state `ft` printed.
fn sweep_text(name: &str, ir: usize, ft: &MrfFile) -> String {
    sweep_text_with(name, ir, ft, "\"CL\", \"CD\", \"Cm\"")
}

/// [`sweep_text`] with these `[output]` columns.
fn sweep_text_with(name: &str, ir: usize, ft: &MrfFile, columns: &str) -> String {
    let s = |k: &str| {
        ft.scalar(k)
            .unwrap_or_else(|| panic!("{name} {ir}: no {k}"))
    };
    let model = runs_dir().join(format!("{name}.avl"));
    let mut text = format!(
        "[sweep]\nmodel = {:?}\ncase = {ir}\nsampling = \"zip\"\n",
        model.display().to_string()
    );
    let mut param = |path: &str, x: f64| {
        text.push_str(&format!(
            "\n[[parameter]]\npath = {path:?}\nvalues = [{x:?}]\n"
        ));
    };
    param("alpha", s("Alpha"));
    param("beta", s("Beta"));
    // The run file's rates are the stability-axis ones (AVL's default).
    param("pb2V", s("p'b/2V"));
    param("qc2V", s("qc/2V"));
    param("rb2V", s("r'b/2V"));
    param("Mach", s("Mach"));
    for (c, x) in &ft.controls {
        param(c, *x);
    }
    text.push_str(&format!("\n[output]\ncolumns = [{columns}]\n"));
    text
}

#[test]
fn every_run_case_at_its_printed_state() {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-run-cases-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mut rows, mut cases, mut worst) = (0, 0, 0.0f64);
    for name in samples() {
        let name = name.as_str();
        let reference = reference_case(name).unwrap();
        let (case, _) = load_case(name);
        let nrun = match &case.run {
            volar_io::case::RunFile::Read { tables, .. } => tables.nrun,
            // AVL's one default case (RUNINI).
            _ => 1,
        };
        assert_eq!(reference.forces.len(), nrun, "{name}");
        cases += nrun;
        for (k, ft) in reference.forces.iter().enumerate() {
            let ir = k + 1;
            let what = format!("{name} case {ir}");
            let path = dir.join(format!("{name}-{ir}.toml"));
            std::fs::write(&path, sweep_text(name, ir, ft)).unwrap();
            let text = run_sweep_file(&path, AxisOptions::default(), Some(false))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let table = read_sweep_file_csv(&text).unwrap();
            assert_eq!(table.rows.len(), 1, "{what}");
            rows += 1;
            let got = table.rows[0]
                .result
                .as_ref()
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let s = |key: &str| ft.scalar(key).unwrap();
            let want = [s("CLtot"), s("CDtot"), s("Cmtot")];
            let size = want.iter().fold(1e-3f64, |a, x| a.max(x.abs()));
            let off = |a: &[f64], b: &[f64]| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| (x - y).abs() / size)
                    .fold(0.0f64, f64::max)
            };
            let err = off(got, &want);
            // 1e-13 with glibc's libm (AVL's outputs were made with it);
            // elsewhere the standing off-glibc allowance, 1e-12 of the
            // largest (hers-gp10 case 1 is 1.1e-13 with musl). Both well
            // inside the row's 1e-10.
            let tol = volar_testdata::exact_match_tol().unwrap_or(1e-13);
            assert!(err <= tol, "{what}: {got:?} vs AVL {want:?} ({err:e})");
            worst = worst.max(err);
        }
    }
    assert_eq!(rows, cases);
    // Every FT reference output (the 89 of T387).
    assert_eq!(cases, 89);
    eprintln!("{rows} run cases, worst {worst:e} of the largest total");
    let _ = std::fs::remove_dir_all(&dir);
}

/// T1562 (T1563: of every sample): every trimmed run case as the base of a
/// sweep whose one point sets only its own Mach number: the sweep trims
/// it (T1553) from a fresh state, where AVL's session started from the
/// previous case's state, so the two agree to the trim's convergence:
/// each trimmed variable (`trim(...)` columns) to AVL's FT header
/// (degrees, rates as `pb/2V`, deflections), CL, CD and Cm to the largest
/// total. The task asks 1e-8; Newton's last step leaves 2e-13 at worst,
/// so both are held to 1e-11.
#[test]
fn every_trimmed_run_case_trims_to_avls_state() {
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-trim-cases-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (mut trimmed, mut worst) = (0, 0.0f64);
    for name in samples() {
        let name = name.as_str();
        let reference = reference_case(name).unwrap();
        let model = runs_dir().join(format!("{name}.avl"));
        for (k, ft) in reference.forces.iter().enumerate() {
            let ir = k + 1;
            let what = format!("{name} case {ir}");
            let s = |key: &str| ft.scalar(key).unwrap_or_else(|| panic!("{what}: no {key}"));
            let path = dir.join(format!("{name}-{ir}.toml"));
            std::fs::write(
                &path,
                format!(
                    "[sweep]\nmodel = {:?}\ncase = {ir}\n\n[[parameter]]\npath = \"Mach\"\n\
                     values = [{:?}]\n\n[output]\ncolumns = [\"CL\", \"CD\", \"Cm\"]\n",
                    model.display().to_string(),
                    s("Mach")
                ),
            )
            .unwrap();
            let text = run_sweep_file(&path, AxisOptions::default(), Some(false))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let table = read_sweep_file_csv(&text).unwrap();
            if !table.outputs.iter().any(|c| c == "iterations") {
                continue; // a directly set case: T1285 covers it
            }
            trimmed += 1;
            let got = table.rows[0]
                .result
                .as_ref()
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let want = [s("CLtot"), s("CDtot"), s("Cmtot")];
            let size = want.iter().fold(1e-3f64, |a, x| a.max(x.abs()));
            for (j, w) in want.iter().enumerate() {
                let err = (got[j] - w).abs() / size;
                assert!(err <= 1e-11, "{what}: column {j}: {} vs {w}", got[j]);
                worst = worst.max(err);
            }
            for (col, x) in table.outputs.iter().zip(got) {
                let Some(v) = col.strip_prefix("trim(").and_then(|c| c.strip_suffix(')')) else {
                    continue;
                };
                let want = match v {
                    "alpha" => s("Alpha"),
                    "beta" => s("Beta"),
                    "pb2V" => s("p'b/2V"),
                    "qc2V" => s("qc/2V"),
                    "rb2V" => s("r'b/2V"),
                    c => {
                        ft.controls
                            .iter()
                            .find(|(n, _)| n == c)
                            .unwrap_or_else(|| panic!("{what}: no control {c}"))
                            .1
                    }
                };
                let err = (x - want).abs() / want.abs().max(1.0);
                assert!(err <= 1e-11, "{what}: {col} {x} vs AVL's {want}");
                worst = worst.max(err);
            }
        }
    }
    eprintln!("{trimmed} trimmed run cases, worst {worst:e}");
    // The 46 trimmed reference cases (T387); the other 43 are direct.
    assert_eq!(trimmed, 46);
    let _ = std::fs::remove_dir_all(&dir);
}

/// T1564: the derivative columns of every reference case at its printed
/// state (the ST output's header) equal AVL's `st-N.txt` (CLa, CYb, Clp,
/// Cmq, Cnr, Cma) to 1e-12 of the largest of them (the task asks 1e-10;
/// the worst measured is 2e-14). Where AVL's session
/// kept a stale body setup (bd2's and bdc's later cases, whose bodies'
/// rate terms keep the first case's reference point), the sweep is
/// VOLAR's fresh solve (to 1e-12) and the session solve is AVL's.
#[test]
fn derivative_columns_equal_avls_st() {
    use common::{load_case, printed_point, solved};
    use volar_aero::sweep::{DERIVATIVES, derivative_values};
    let dir = std::env::temp_dir().join(format!(
        "volar-sweep-st-cases-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let columns = DERIVATIVES.map(|d| format!("{d:?}")).join(", ");
    let (mut cases, mut stale, mut worst) = (0, Vec::new(), 0.0f64);
    for name in samples() {
        let name = name.as_str();
        let reference = reference_case(name).unwrap();
        let (case, mesh) = load_case(name);
        let refs = volar_aero::references(&case.avl.header);
        for (k, st) in reference.stability.iter().enumerate() {
            let ir = k + 1;
            let what = format!("{name} case {ir}");
            let path = dir.join(format!("{name}-{ir}.toml"));
            std::fs::write(&path, sweep_text_with(name, ir, st, &columns)).unwrap();
            let text = run_sweep_file(&path, AxisOptions::default(), Some(false))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            let table = read_sweep_file_csv(&text).unwrap();
            let got = &table.rows[0]
                .result
                .as_ref()
                .unwrap_or_else(|e| panic!("{what}: {e}"))[..6];
            let want = DERIVATIVES.map(|d| st.scalar(d).unwrap_or_else(|| panic!("{what}: {d}")));
            let size = want.iter().fold(1e-3f64, |a, x| a.max(x.abs()));
            let off = |a: &[f64], b: &[f64]| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| (x - y).abs() / size)
                    .fold(0.0f64, f64::max)
            };
            cases += 1;
            let err = off(got, &want);
            if err <= 1e-12 {
                worst = worst.max(err);
                continue;
            }
            let p = printed_point(&case, st, k, &what);
            let d = |session| {
                let s = solved(&case, &mesh, &p, k, session).unwrap();
                derivative_values(&p, &s, refs, AxisOptions::default())
            };
            assert!(
                off(got, &d(false)) <= 1e-12,
                "{what}: {got:?} is not the fresh solve's {:?}",
                d(false)
            );
            assert!(
                off(&d(true), &want) <= 1e-10,
                "{what}: {got:?} vs AVL's {want:?}, the session solve {:?}",
                d(true)
            );
            stale.push(what);
        }
    }
    eprintln!("{cases} cases, worst {worst:e}; stale body setup: {stale:?}");
    assert_eq!(cases, 89);
    let want: Vec<String> = ["bd2", "bdc"]
        .iter()
        .flat_map(|n| (2..=7).map(move |k| format!("{n} case {k}")))
        .collect();
    assert_eq!(stale, want);
    let _ = std::fs::remove_dir_all(&dir);
}
