//! T857: `ravl modes --json` gives each case's modes with their unit-norm
//! eigenvectors, named by AVL's state names.
//!
//! - plane (8 modes), b737 and supra (five cases): every mode's eigenvalue
//!   and eigenvector component equals `ravl_dyn::eigen::eigenmodes` of the
//!   system `ravl_cli::dynamics::session_systems` builds, to the last bit,
//!   in the eigenvalues' order (by real part, then the positive imaginary
//!   part first).
//! - The vectors: twelve components named `u w q the v p r phi x y z psi`,
//!   unit 2-norm, `A v = lambda v`, conjugate pairs with conjugate vectors;
//!   each mode's eigenvalue is its `eigenvalues` entry.

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use ravl_cli::dynamics::{CaseSystem, Loaded, Outcome, session_systems};
use ravl_dyn::eigen::eigenmodes;
use ravl_dyn::sysmat::NSYS;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, companion_path};
use ravl_io::run::names::RunNames;
use ravl_io::run::read::{RunTables, read_run_bytes};
use ravl_testdata::runs_dir;
use serde_json::Value;

const NAMES: [&str; 12] = [
    "u", "w", "q", "the", "v", "p", "r", "phi", "x", "y", "z", "psi",
];

fn sample(name: &str) -> PathBuf {
    runs_dir().join(name)
}

/// The configuration as `ravl response` reads it, built here from the
/// library's own readers.
fn loaded(path: &Path) -> Loaded {
    let bytes = std::fs::read(path).unwrap();
    let dir = path.parent().unwrap();
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = ravl_geom::input::load_avl_bytes(&bytes, dir).unwrap();
    let run_path = companion_path(path, "run");
    let controls = file.control_name_bytes();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(
        &std::fs::read(&run_path).unwrap(),
        &RunNames::new(&controls),
        &mut tables,
    );
    assert!(report.error.is_none());
    let mesh = Mesh::from_avl(&file, dir, latin1).unwrap();
    Loaded {
        file,
        mesh,
        run: RunFile::Read { tables, report },
        run_name: run_path.display().to_string(),
        unitl: Loaded::unitl_for(path),
    }
}

fn case_system(path: &Path, case: usize) -> CaseSystem {
    let l = loaded(path);
    let mut out = session_systems(&l, &[case]).unwrap();
    assert_eq!(out.len(), 1);
    match out.remove(0) {
        (c, Outcome::System(cs)) => {
            assert_eq!(c, case);
            *cs
        }
        (_, Outcome::Skipped(lines)) => panic!("{lines:?}"),
    }
}

fn json(path: &Path) -> Value {
    let out = Command::cargo_bin("ravl")
        .unwrap()
        .args(["modes", "--json", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    serde_json::from_slice(&out.stdout).unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("{v}"))
}

#[test]
fn modes_equal_the_library_bit_for_bit() {
    let mut total = 0;
    for (file, n_cases) in [("plane.avl", 1), ("b737.avl", 1), ("supra.avl", 5)] {
        let path = sample(file);
        let v = json(&path);
        let cases = v["cases"].as_array().unwrap();
        assert_eq!(cases.len(), n_cases, "{file}");
        for c in cases {
            let k = usize::try_from(c["case"].as_u64().unwrap()).unwrap();
            let cs = case_system(&path, k);
            let inp = &cs.inputs;
            let mut want = eigenmodes(
                &cs.system.a,
                inp.parval[ravl_dyn::sysmat::ip::VEE],
                inp.bref,
                inp.unitl,
            )
            .unwrap();
            want.sort_by(|a, b| {
                a.value
                    .re
                    .total_cmp(&b.value.re)
                    .then(b.value.im.total_cmp(&a.value.im))
            });
            let modes = c["modes"].as_array().unwrap();
            let values = c["eigenvalues"].as_array().unwrap();
            assert_eq!(modes.len(), want.len(), "{file} {k}");
            assert_eq!(modes.len(), values.len(), "{file} {k}");
            if file == "plane.avl" {
                assert_eq!(modes.len(), 8);
            }
            let a = &cs.system.a;
            let anorm = a.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()));
            for (i, (m, w)) in modes.iter().zip(&want).enumerate() {
                let at = format!("{file} case {k} mode {}", i + 1);
                assert_eq!(f(&m["re"]).to_bits(), w.value.re.to_bits(), "{at}");
                assert_eq!(f(&m["im"]).to_bits(), w.value.im.to_bits(), "{at}");
                // The same eigenvalue as the eigenvalue list (another
                // faer routine) to round-off.
                let (er, ei) = (f(&values[i]["re"]), f(&values[i]["im"]));
                let size = w.value.re.hypot(w.value.im);
                assert!(
                    (er - w.value.re).hypot(ei - w.value.im) <= 1e-12 * size,
                    "{at}"
                );
                let vector = m["vector"].as_array().unwrap();
                assert_eq!(vector.len(), NSYS, "{at}");
                let mut x = [(0.0, 0.0); NSYS];
                for (j, comp) in vector.iter().enumerate() {
                    assert_eq!(comp["state"], NAMES[j], "{at}");
                    let (re, im) = (f(&comp["re"]), f(&comp["im"]));
                    assert_eq!(re.to_bits(), w.vector[j].re.to_bits(), "{at} {}", NAMES[j]);
                    assert_eq!(im.to_bits(), w.vector[j].im.to_bits(), "{at} {}", NAMES[j]);
                    x[j] = (re, im);
                }
                let norm: f64 = x.iter().map(|(r, i)| r * r + i * i).sum::<f64>().sqrt();
                assert!((norm - 1.0).abs() <= 1e-14, "{at}: {norm}");
                // A x = lambda x.
                let (lr, li) = (w.value.re, w.value.im);
                for (row, ar) in a.iter().enumerate() {
                    let (mut sr, mut si) = (0.0, 0.0);
                    for (aij, (xr, xi)) in ar.iter().zip(&x) {
                        sr += aij * xr;
                        si += aij * xi;
                    }
                    let (er, ei) = (lr * x[row].0 - li * x[row].1, lr * x[row].1 + li * x[row].0);
                    assert!(
                        (sr - er).hypot(si - ei) <= 1e-10 * (anorm + size),
                        "{at} row {row}"
                    );
                }
                total += 1;
            }
            // Conjugate pairs: neighbours with opposite imaginary parts
            // have conjugate vectors.
            for p in modes.windows(2) {
                if f(&p[0]["im"]) > 0.0 && f(&p[1]["im"]) == -f(&p[0]["im"]) {
                    for (c0, c1) in p[0]["vector"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .zip(p[1]["vector"].as_array().unwrap())
                    {
                        assert_eq!(f(&c0["re"]), f(&c1["re"]), "{file} {k}");
                        assert_eq!(f(&c0["im"]), -f(&c1["im"]), "{file} {k}");
                    }
                }
            }
        }
    }
    assert!(total >= 8 + 8 + 5 * 8, "{total}");
}
