//! T764: trims that start from a sideslipped state. One recorded AVL session
//! per sample (`tests/data/trimbeta/<case>.keys`, `.log` and the EXEC
//! probe's `-probe.txt`) sets T390's state directly (alpha 4, beta 4 deg,
//! roll and yaw rates, the rudder at 5 deg), then drives beta by the yawing
//! moment and the rudder by the side force, then alpha by a CL of 0.5 as
//! well. VOLAR's session must build every iteration at AVL's state (to 1e-12
//! of the state's peak, from the probe), with AVL's residuals (to 1e-12 of
//! the probe's row peak), in AVL's number of iterations, and print AVL's
//! steps (round-off steps excepted).

mod common;

use common::load_case;
use volar_aero::{AxisOptions, Session, TRIM_ITERATIONS, case_constraints, trim_listing};
use volar_testdata::{GLIBC_MATH, workspace_root};

/// A printed step that is round-off on both sides.
const NOISE: f64 = 1e-9;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join("tests/data/trimbeta").join(name))
        .unwrap()
        .replace("\r\n", "\n")
}

fn nums(s: &str) -> Vec<f64> {
    s.split_whitespace().map(|t| t.parse().unwrap()).collect()
}

/// One iteration the probe printed: the state (alpha, beta, body rates,
/// then the deflections) and each row's residual and largest entry.
struct Iteration {
    state: Vec<f64>,
    rows: Vec<(f64, f64)>,
}

fn probe(name: &str) -> Vec<Iteration> {
    let mut out: Vec<Iteration> = Vec::new();
    for line in read(&format!("{name}-probe.txt")).lines() {
        if let Some(rest) = line.strip_prefix(" XSTATE") {
            let v = nums(rest);
            assert_eq!(v.len(), 6, "{line}");
            out.push(Iteration {
                state: v[1..].to_vec(),
                rows: Vec::new(),
            });
        } else if let Some(rest) = line.strip_prefix(" XDELCON") {
            out.last_mut().unwrap().state.extend(nums(rest));
        } else if let Some(rest) = line.strip_prefix(" XROW") {
            let v = nums(rest);
            let peak = v[1..].iter().fold(0.0f64, |a, x| a.max(x.abs()));
            out.last_mut().unwrap().rows.push((v[1], peak));
        } else {
            panic!("{name}: unexpected line {line}");
        }
    }
    out
}

/// Each X's step lines in the plain log.
fn logged(name: &str) -> Vec<Vec<String>> {
    let log = read(&format!("{name}.log"));
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with(" iter d(alpha)") {
            out.push(
                lines[i + 1..]
                    .iter()
                    .take_while(|s| s.len() > 4 && s[1..4].trim().parse::<usize>().is_ok())
                    .map(|s| s.to_string())
                    .collect(),
            );
        }
    }
    out
}

/// The session's changes to run case 1, one list per X (1-based variable,
/// 1-based constraint, value), for a sample with `n` controls whose rudder
/// is control `rudder` (from 1).
fn changes(n: usize, rudder: usize) -> Vec<Vec<(usize, usize, f64)>> {
    let mut direct: Vec<(usize, usize, f64)> = vec![
        (1, 1, 4.0),
        (2, 2, 4.0),
        (3, 3, 0.05),
        (4, 4, 0.0),
        (5, 5, 0.03),
    ];
    for k in 1..=n {
        let value = if k == rudder { 5.0 } else { 0.0 };
        direct.push((5 + k, 10 + k, value));
    }
    vec![
        direct,
        // beta by the yawing moment, the rudder by the side force.
        vec![(2, 10, 0.0), (5 + rudder, 7, 0.0)],
        // alpha by CL.
        vec![(1, 6, 0.5)],
    ]
}

/// Replays one session; returns (iterations, printed numbers, round-off).
fn replay(name: &str, rudder: usize, iterations: [usize; 3]) -> (usize, usize, usize) {
    let (case, mesh) = load_case(name);
    let n = mesh.n_controls;
    let keys = read(&format!("{name}.keys"));
    assert!(keys.contains(&format!("\nb ym 0\nd{rudder} s 0\nx\na c 0.5\nx\n")));
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let printed = probe(name);
    let logged = logged(name);
    assert_eq!(logged.len(), 3, "{name}");
    let mut run = case_constraints(&case.run, &case.avl.header, n, 0).unwrap();
    let mut session = Session::new();
    let mut probe_rows = printed.iter();
    let (mut steps_seen, mut numbers, mut noise) = (0, 0, 0);
    for (x, (change, lines)) in changes(n, rudder).iter().zip(&logged).enumerate() {
        let what = format!("{name} X {}", x + 1);
        for &(v, c, value) in change {
            run.icon[v - 1] = c;
            run.conval[c - 1] = value;
        }
        let t = session
            .exec(
                &case.avl,
                &mesh,
                &run,
                &vec![0.0; mesh.n_designs],
                TRIM_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(t.steps.len(), iterations[x], "{what}");
        assert_eq!(t.steps.len(), lines.len(), "{what}");
        // Every iteration at AVL's state, with AVL's residuals.
        for (k, step) in t.steps.iter().enumerate() {
            let it = probe_rows.next().unwrap();
            let mut ours = vec![step.alpha, step.beta, step.wrot.x, step.wrot.y, step.wrot.z];
            ours.extend(&step.delcon);
            assert_eq!(ours.len(), it.state.len(), "{what}");
            let peak = it.state.iter().fold(1e-3f64, |a, v| a.max(v.abs()));
            for (o, w) in ours.iter().zip(&it.state) {
                assert!(
                    (o - w).abs() <= 1e-12 * peak,
                    "{what} step {}: {o:e} vs {w:e}",
                    k + 1
                );
            }
            assert_eq!(step.residuals.len(), it.rows.len(), "{what}");
            for (r, (w, row_peak)) in step.residuals.iter().zip(&it.rows) {
                assert!(
                    (r - w).abs() <= 1e-12 * row_peak.max(w.abs()),
                    "{what} step {}: residual {r:e} vs {w:e}",
                    k + 1
                );
            }
            steps_seen += 1;
        }
        // AVL's printed steps.
        let listing = String::from_utf8(trim_listing(&names, &t.steps)).unwrap();
        for (o, l) in listing.lines().skip(1).zip(lines) {
            assert_eq!((o.len(), &o[..4]), (l.len(), &l[..4]), "{what}");
            for (a, b) in o.as_bytes()[4..]
                .chunks(11)
                .zip(l.as_bytes()[4..].chunks(11))
            {
                let (a, b) = (
                    std::str::from_utf8(a).unwrap(),
                    std::str::from_utf8(b).unwrap(),
                );
                let (p, q): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
                numbers += 1;
                if p.abs() < NOISE && q.abs() < NOISE {
                    noise += 1;
                } else {
                    assert_eq!(a, b, "{what}: {o} vs {l}");
                }
            }
        }
    }
    assert!(probe_rows.next().is_none(), "{name}: probe iterations left");
    (steps_seen, numbers, noise)
}

#[test]
fn vanilla_trims_from_sideslip_as_avl_does() {
    let counts = replay("vanilla", 4, [2, 4, 4]);
    eprintln!("vanilla {counts:?}");
    assert_eq!(counts.0, 10);
    assert_eq!(counts.1, 90);
    // Which steps are round-off on both sides depends on the math library.
    if GLIBC_MATH {
        assert_eq!(counts.2, 61);
    }
}

/// bd converges only linearly once the side force drives the rudder: AVL's
/// side-force row misses `CDREF * VINF_B(2)` (T334), and VOLAR keeps it so.
#[test]
fn bd_trims_from_sideslip_as_avl_does() {
    let counts = replay("bd", 2, [2, 6, 7]);
    eprintln!("bd {counts:?}");
    assert_eq!(counts.0, 15);
    assert_eq!(counts.1, 105);
    if GLIBC_MATH {
        assert_eq!(counts.2, 57);
    }
}
