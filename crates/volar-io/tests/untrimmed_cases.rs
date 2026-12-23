//! T089: the reference run cases that need no trim, for the Phase 3 force
//! checks. A run case needs no trim when every variable is set directly:
//! alpha, beta and the three rates by their own value, and every control
//! by its own deflection. `tests/data/untrimmed-cases.txt` lists them; this
//! test derives the list again from the samples' `.run` files (AVL's single
//! default case for a sample without one) and compares.
//! `VOLAR_UPDATE_SNAPSHOTS=1` rewrites the file.

use std::fmt::Write as _;

use volar_io::case::{RunFile, load};
use volar_io::run::tables::{ICTOT, IVTOT, Variable};
use volar_testdata::{outputs_dir, runs_dir, sample_cases};

const HEADER: &str = "\
# T089: AVL 3.52 reference run cases that need no trim: alpha, beta, pb/2V,
# qc/2V, rb/2V and every control set directly to a value. One line per case:
# <sample> <case>: <variable>=<value> ..., with the controls by name.
# Samples without a .run file have AVL's one default case (all zero).
# Derived by crates/volar-io/tests/untrimmed_cases.rs; VOLAR_UPDATE_SNAPSHOTS=1
# rewrites it.
";

/// The list, and the number of reference cases looked at.
fn derive() -> (String, usize, usize) {
    let mut out = String::from(HEADER);
    let (mut total, mut untrimmed) = (0, 0);
    for name in sample_cases() {
        let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
        let controls = case.avl.control_names();
        let nc = controls.len();
        let n_ref = std::fs::read_dir(outputs_dir().join(&name))
            .unwrap()
            .filter(|e| {
                let f = e.as_ref().unwrap().file_name();
                let f = f.to_string_lossy();
                f.starts_with("ft-") && f.ends_with(".txt")
            })
            .count();
        // (constraint index of each variable, its value) per case.
        let cases: Vec<Vec<(usize, f64)>> = match &case.run {
            RunFile::Missing => {
                // RUNINI: every variable fixed to its own value, 0.
                let mut v: Vec<(usize, f64)> = Variable::ALL
                    .iter()
                    .map(|v| (v.default_constraint().index(), 0.0))
                    .collect();
                v.extend((1..=nc).map(|n| (ICTOT + n, 0.0)));
                vec![v]
            }
            RunFile::Read { tables, .. } => (0..tables.nrun)
                .map(|ir| {
                    tables.icon[ir]
                        .iter()
                        .map(|&ic| {
                            (
                                ic,
                                if ic == 0 {
                                    0.0
                                } else {
                                    tables.conval[ir][ic - 1]
                                },
                            )
                        })
                        .collect()
                })
                .collect(),
            RunFile::ReadError { .. } => panic!("{name}: run file read error"),
        };
        // AVL ran every case of the file (or its default case).
        assert_eq!(n_ref, cases.len(), "{name}");
        for (ir, vars) in cases.iter().enumerate() {
            total += 1;
            // Every sample case sets every variable (AVL leaves ICON 0, no
            // constraint, for one a file skips).
            assert!(
                vars.iter().all(|&(ic, _)| ic != 0),
                "{name} case {}",
                ir + 1
            );
            let direct = vars.iter().enumerate().all(|(iv, &(ic, _))| {
                if iv < IVTOT {
                    ic == Variable::ALL[iv].default_constraint().index()
                } else {
                    ic == ICTOT + (iv - IVTOT + 1)
                }
            });
            if !direct {
                continue;
            }
            untrimmed += 1;
            let _ = write!(out, "{name} {}:", ir + 1);
            for (iv, &(_, value)) in vars.iter().enumerate() {
                let label = if iv < IVTOT {
                    String::from_utf8_lossy(&Variable::ALL[iv].name())
                        .trim()
                        .to_string()
                } else {
                    controls[iv - IVTOT].to_string()
                };
                let _ = write!(out, " {label}={value:?}");
            }
            out.push('\n');
        }
    }
    (out, total, untrimmed)
}

#[test]
fn untrimmed_case_list_is_current() {
    let path = volar_testdata::workspace_root().join("tests/data/untrimmed-cases.txt");
    let (text, total, untrimmed) = derive();
    if std::env::var("VOLAR_UPDATE_SNAPSHOTS").as_deref() == Ok("1") {
        std::fs::write(&path, &text).unwrap();
    }
    let saved = std::fs::read_to_string(&path)
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(saved, text, "regenerate with VOLAR_UPDATE_SNAPSHOTS=1");
    println!("{untrimmed} of {total} reference cases need no trim");
    assert_eq!((total, untrimmed), (TOTAL, UNTRIMMED));
}

/// Reference run cases (one per `ft-<n>.txt`) and those needing no trim.
const TOTAL: usize = 89;
const UNTRIMMED: usize = 43;
