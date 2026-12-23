//! T760: a trim whose target is NaN or infinite. Recorded plane sessions
//! (`tests/data/trimnan/<name>.keys` and `.log`, plain AVL 3.52 in
//! `reference/avl-3.52/runs`) set a CL of NaN, +Inf or -Inf, an alpha of
//! NaN or an aileron of NaN, and execute. AVL's Newton system then holds a
//! NaN, every step of all `NITMAX` iterations is NaN, and AVL prints "Trim
//! convergence failed", leaving a NaN state. VOLAR's session must do the
//! same: the same 20 printed lines, `TrimError::NotConverged` with AVL's
//! message, never a converged trim with a NaN state.
//!
//! `plane-recover` shows that the NaN stays in the session: after the NaN
//! CL, a CL of 0.5, then every control held by its own deflection, then
//! alpha set directly, all fail the same way, because `EXEC` sets only the
//! five flight variables directly and a NaN deflection never leaves the
//! Newton update.

mod common;

use common::load_case;
use volar_aero::{
    AxisOptions, Session, TRIM_ITERATIONS, TrimError, case_constraints, trim_listing,
};
use volar_testdata::workspace_root;

/// Each X of the log: its step lines and the line after them.
fn logged(log: &str) -> Vec<(Vec<String>, String)> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if !l.starts_with(" iter d(alpha)") {
            continue;
        }
        let steps: Vec<String> = lines[i + 1..]
            .iter()
            .take_while(|s| s.len() > 4 && s[1..4].trim().parse::<usize>().is_ok())
            .map(|s| s.to_string())
            .collect();
        let after = lines[i + 1 + steps.len()].to_string();
        out.push((steps, after));
    }
    out
}

/// The recorded sessions and the keys' changes to plane's run case 1, one
/// list per X (1-based variable, 1-based constraint, value; variables 1
/// alpha, 6 to 8 the controls; constraints 1 alpha, 6 CL, 11 to 13 the
/// controls' own deflections).
#[allow(clippy::type_complexity)]
fn sessions() -> Vec<(&'static str, Vec<Vec<(usize, usize, f64)>>)> {
    vec![
        ("plane-cl-nan", vec![vec![(1, 6, f64::NAN)]]),
        ("plane-cl-inf", vec![vec![(1, 6, f64::INFINITY)]]),
        ("plane-cl-minf", vec![vec![(1, 6, f64::NEG_INFINITY)]]),
        ("plane-alpha-nan", vec![vec![(1, 1, f64::NAN)]]),
        ("plane-d1-nan", vec![vec![(6, 11, f64::NAN)]]),
        (
            "plane-recover",
            vec![
                vec![(1, 6, f64::NAN)],
                vec![(1, 6, 0.5)],
                vec![(6, 11, 0.0), (7, 12, 0.0), (8, 13, 0.0)],
                vec![(1, 1, 2.0)],
            ],
        ),
    ]
}

#[test]
fn a_nan_target_fails_as_avl_does() {
    let (case, mesh) = load_case("plane");
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let (mut runs, mut lines) = (0, 0);
    for (name, changes) in sessions() {
        let log = std::fs::read_to_string(
            workspace_root().join(format!("tests/data/trimnan/{name}.log")),
        )
        .unwrap()
        .replace("\r\n", "\n");
        let logged = logged(&log);
        assert_eq!(logged.len(), changes.len(), "{name}");
        let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
        assert_eq!(run.icon, [6, 2, 3, 4, 5, 8, 9, 10], "plane's case 1");
        let mut session = Session::new();
        for (k, (change, (avl_steps, after))) in changes.iter().zip(&logged).enumerate() {
            let what = format!("{name} X {}", k + 1);
            for &(v, c, x) in change {
                run.icon[v - 1] = c;
                run.conval[c - 1] = x;
            }
            let r = session.exec(
                &case.avl,
                &mesh,
                &run,
                &[],
                TRIM_ITERATIONS,
                AxisOptions::default(),
            );
            let Err(e @ TrimError::NotConverged { steps, point }) = &r else {
                panic!("{what}: {r:?}");
            };
            // AVL's line after the steps, and its 20 steps, byte for byte.
            assert_eq!(&e.message(), after, "{what}");
            assert_eq!(steps.len(), TRIM_ITERATIONS, "{what}");
            let listing = String::from_utf8(trim_listing(&names, steps)).unwrap();
            let ours: Vec<&str> = listing.lines().skip(1).collect();
            assert_eq!(ours, *avl_steps, "{what}");
            // Every step and the state left are NaN; the residuals are
            // infinite at the first step of an infinite target, NaN after.
            for (i, s) in steps.iter().enumerate() {
                assert!(s.step.iter().all(|x| x.is_nan()), "{what}: {:?}", s.step);
                let first_inf = i == 0 && change.iter().any(|c| c.2.is_infinite());
                if first_inf {
                    assert!(s.largest_residual.is_infinite(), "{what}");
                } else {
                    assert!(s.largest_residual.is_nan(), "{what} step {}", i + 1);
                }
            }
            assert!(point.alpha.is_nan(), "{what}");
            assert!(point.delcon.iter().all(|d| d.is_nan()), "{what}");
            runs += 1;
            lines += ours.len();
        }
    }
    assert_eq!((runs, lines), (9, 180));
}
