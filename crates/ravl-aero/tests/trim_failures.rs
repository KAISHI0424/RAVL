//! T753: EXEC's failures as AVL shows them. A recorded plane session
//! (`tests/data/trimfail/plane.keys` and `.log`, plain AVL 3.52 in
//! `reference/avl-3.52/runs`) executes four cases in a row, each starting
//! from the state the previous one left: a CL of 60 (alpha too large), a
//! rolling moment of 5 by the roll rate alone (roll rate too large), a
//! yawing moment of 5 by the yaw rate alone (yaw rate too large), then a
//! case that converges. RAVL's session gives the same steps (round-off
//! excepted), the same failures and the same message text, its value to
//! 1e-10.
//!
//! "Trim convergence failed" (20 iterations without a step below `EPS`)
//! is not reached by any case tried; its text is checked in `trim_loop.rs`.

mod common;

use common::load_case;
use ravl_aero::{
    AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, TrimError, TrimLimit, case_constraints,
    trim_listing,
};
use ravl_testdata::workspace_root;

/// A printed step that is round-off on both sides.
const NOISE: f64 = 1e-9;

/// Each X of the log: its step lines and the failure line after them.
fn logged(log: &str) -> Vec<(Vec<String>, Option<String>)> {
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
        let next = lines[i + 1 + steps.len()];
        let failure = next.starts_with(" Cannot trim.").then(|| next.to_string());
        out.push((steps, failure));
    }
    out
}

#[test]
fn failures_follow_avls_session() {
    let (case, mesh) = load_case("plane");
    let log = std::fs::read_to_string(workspace_root().join("tests/data/trimfail/plane.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let runs = logged(&log);
    assert_eq!(runs.len(), 4);
    // The keys' changes to plane's run case 1, in order (1-based ICON
    // indices: 1 alpha, 3 pb/2V, 5 rb/2V, 6 CL, 8 Cl, 10 Cn, 11.. controls).
    let set = |r: &mut RunConstraints, variable: usize, constraint: usize, value: f64| {
        r.icon[variable - 1] = constraint;
        r.conval[constraint - 1] = value;
    };
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    assert_eq!(run.icon, [6, 2, 3, 4, 5, 8, 9, 10], "plane's case 1");
    let mut session = Session::new();
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let changes: [&[(usize, usize, f64)]; 4] = [
        &[(1, 6, 60.0)],
        &[(1, 1, 0.0), (6, 11, 0.0), (3, 8, 5.0)],
        &[(3, 3, 0.0), (6, 8, 0.0), (8, 13, 0.0), (5, 10, 5.0)],
        &[(5, 5, 0.0), (8, 10, 0.01), (3, 3, 0.05)],
    ];
    let expected = [
        Some(TrimLimit::Alpha),
        Some(TrimLimit::RollRate),
        Some(TrimLimit::YawRate),
        None,
    ];
    let (mut numbers, mut noise) = (0, 0);
    for (k, ((change, want), (lines, failure))) in
        changes.iter().zip(expected).zip(&runs).enumerate()
    {
        for &(v, c, x) in *change {
            set(&mut run, v, c, x);
        }
        let r = session.exec(
            &case.avl,
            &mesh,
            &run,
            &[],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        );
        let steps = match &r {
            Ok(t) => &t.steps,
            Err(TrimError::TooLarge { steps, .. }) => steps,
            Err(e) => panic!("X {}: {e:?}", k + 1),
        };
        let listing = String::from_utf8(trim_listing(&names, steps)).unwrap();
        let ours: Vec<&str> = listing.lines().skip(1).collect();
        assert_eq!(ours.len(), lines.len(), "X {}: steps", k + 1);
        for (o, l) in ours.iter().zip(lines) {
            assert_eq!((o.len(), &o[..4]), (l.len(), &l[..4]), "X {}", k + 1);
            for (a, b) in o.as_bytes()[4..]
                .chunks(11)
                .zip(l.as_bytes()[4..].chunks(11))
            {
                let (a, b) = (
                    std::str::from_utf8(a).unwrap(),
                    std::str::from_utf8(b).unwrap(),
                );
                let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
                numbers += 1;
                if x.abs() < NOISE && y.abs() < NOISE {
                    noise += 1;
                } else {
                    assert_eq!(a, b, "X {}: {o} vs {l}", k + 1);
                }
            }
        }
        match (&r, want, failure) {
            (Ok(_), None, None) => {}
            (Err(e @ TrimError::TooLarge { limit, value, .. }), Some(w), Some(line)) => {
                assert_eq!(*limit, w, "X {}", k + 1);
                let (head, avl_value) = line.split_once('=').unwrap();
                let msg = e.message();
                assert_eq!(msg.split_once('=').unwrap().0, head, "X {}", k + 1);
                let avl_value: f64 = avl_value.trim().parse().unwrap();
                assert!(
                    (value - avl_value).abs() <= 1e-10 * avl_value.abs(),
                    "X {}: {value} vs {avl_value}",
                    k + 1
                );
                // The value's field is AVL's list-directed one.
                assert_eq!(msg.len(), line.len(), "X {}", k + 1);
            }
            other => panic!("X {}: {other:?}", k + 1),
        }
    }
    eprintln!("{numbers} printed steps, {noise} round-off");
    assert_eq!(numbers, 48);
}
