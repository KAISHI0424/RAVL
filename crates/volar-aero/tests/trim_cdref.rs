//! T782: OPER's `RE` menu `CD` item, against AVL. A recorded bd session
//! (`tests/data/cdreset/bd-re-cd.keys` and `.log`, plain AVL 3.52)
//! executes run case 1 (`CDo` 0.017 from bd.run) and prints its ST, sets
//! `CDo` to 0.03 in `RE` (value on the item's line), executes and prints
//! the ST again, then sets 0.05 (value at AVL's prompt) and does the same.
//!
//! The item sets only `PARVAL(IPCD0)`: AVL resets no setup. VOLAR's
//! `Session::set_cdref` gives AVL's ST, to every printed digit, after each
//! X, with the session's kept setup (the same `Arc`) reused throughout.

mod common;

use std::sync::Arc;

use common::{load_case, logged_st, st_block as block, unsigned_zeros};
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{AxisOptions, Session, TRIM_ITERATIONS, Trimmed, case_constraints, trim_listing};
use volar_testdata::workspace_root;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/cdreset/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

fn unsigned(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| unsigned_zeros(l)).collect()
}

/// The values of one line of AVL's `RE` table (" CD ref: 0.17000E-01").
fn table(log: &str, label: &str) -> Vec<String> {
    log.lines()
        .filter_map(|l| l.strip_prefix(label))
        .map(|v| v.trim().to_string())
        .collect()
}

/// The keys, AVL's reference table after each item, and the STs: only
/// the drag lines (and the x force made of it) move.
#[test]
fn the_recorded_session_sets_cdo_twice() {
    assert_eq!(
        read("bd-re-cd.keys"),
        "oper\nx\nst\n\nre\ncd 0.03\n\nx\nst\n\nre\ncd\n0.05\n\nx\nst\n\n\nquit\n"
    );
    let log = read("bd-re-cd.log");
    assert_eq!(
        table(&log, " CD ref:"),
        ["0.17000E-01", "0.30000E-01", "0.30000E-01", "0.50000E-01"]
    );
    assert_eq!(log.matches("Enter new Added CD0 profile drag:").count(), 1);
    let st = logged_st(&log);
    assert_eq!(st.len(), 3);
    for k in 1..3 {
        assert_eq!(st[k].len(), st[0].len());
        let differ: Vec<&str> = st[0]
            .iter()
            .zip(&st[k])
            .filter(|(a, b)| unsigned_zeros(a) != unsigned_zeros(b))
            .map(|(a, _)| a.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(differ, ["CXtot", "CZtot", "CDtot", "CDvis"], "ST {}", k + 1);
    }
}

/// `CDo` before each X: bd.run's, then the two typed values.
const CDO: [f64; 3] = [0.017, 0.03, 0.05];

/// VOLAR's session against the recorded one; `set` says whether the item
/// is replayed. Returns each X's result.
fn replay(set: bool) -> Vec<Trimmed> {
    let (case, mesh) = load_case("bd");
    let logged = logged_st(&read("bd-re-cd.log"));
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    assert_eq!(run.cdref, CDO[0]);
    let mut session = Session::new();
    let mut kept = None;
    let mut out = Vec::new();
    for (k, avl) in logged.iter().enumerate() {
        if k > 0 && set {
            let before = session.kept_setup().unwrap();
            let reference = session.body_reference();
            session.set_cdref(&mut run, CDO[k]);
            assert_eq!(run.cdref, CDO[k]);
            assert!(Arc::ptr_eq(&before, &session.kept_setup().unwrap()));
            assert_eq!(session.body_reference(), reference);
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
            .unwrap();
        // One setup serves all three cases.
        let now = session.kept_setup().unwrap();
        if let Some(first) = &kept {
            assert!(Arc::ptr_eq(first, &now), "X {}: setup rebuilt", k + 1);
        }
        kept = Some(now);
        assert_eq!(t.point.cdref, run.cdref);
        let state = SolvedState {
            case: &case,
            mesh: &mesh,
            point: &t.point,
            solution: &t.solution,
            run_case: 0,
            axes: AxisOptions::default(),
        };
        let text = state.text(Listing::St);
        let ours = block(text.lines());
        assert_eq!(ours.len(), 69);
        assert_eq!(unsigned(&ours), unsigned(avl), "bd-re-cd X {}", k + 1);
        out.push(t);
    }
    out
}

/// AVL's trim lines (`iter d(alpha) ...`) after each X.
fn logged_steps(log: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with(" iter d(alpha)") {
            out.push(
                lines[i + 1..]
                    .iter()
                    .take_while(|s| s.len() > 4 && s[..4].trim().parse::<usize>().is_ok())
                    .map(|s| s.to_string())
                    .collect(),
            );
        }
    }
    out
}

/// Every ST to the printed digit, the setup kept, AVL's iteration counts,
/// and the drag moving by the change in `CDo`. The later Xs take one
/// Newton step from the converged state (round-off: alpha moves by about
/// 1e-15), so the induced drag and CL move only by that.
#[test]
fn set_cdref_gives_avls_st_and_keeps_the_setup() {
    let t = replay(true);
    let log = read("bd-re-cd.log");
    let steps = logged_steps(&log);
    assert_eq!(steps.iter().map(Vec::len).collect::<Vec<_>>(), [3, 1, 1]);
    assert_eq!(
        t.iter().map(|t| t.steps.len()).collect::<Vec<_>>(),
        [3, 1, 1]
    );
    // The first trim's alpha and elevator steps, as printed.
    let (case, _) = load_case("bd");
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let ours = String::from_utf8(trim_listing(&names, &t[0].steps)).unwrap();
    let column = |l: &str, c: usize| l.split_whitespace().nth(c).unwrap().to_string();
    for (o, a) in ours.lines().skip(1).zip(&steps[0]) {
        assert_eq!((column(o, 1), column(o, 6)), (column(a, 1), column(a, 6)));
    }
    let cd = |k: usize| t[k].solution.totals.loads.cd;
    let cdv = |k: usize| t[k].solution.totals.cdv;
    for k in 0..3 {
        // bd has no strip polars: the viscous drag is CDo alone.
        assert!(
            (cdv(k) - CDO[k]).abs() <= 4.0 * f64::EPSILON * CDO[k],
            "X {}: CDvis {:e}",
            k + 1,
            cdv(k)
        );
        let loads = &t[k].solution.totals.loads;
        assert!((loads.cl - 0.7).abs() <= 1e-12, "X {}: CL", k + 1);
        assert!(loads.cm.x.abs().max(loads.cm.y.abs()).max(loads.cm.z.abs()) <= 1e-12);
    }
    for k in 1..3 {
        let induced = (cd(k) - cdv(k)) - (cd(0) - cdv(0));
        assert!(
            induced.abs() <= 1e-12 * (cd(0) - cdv(0)),
            "X {}: induced drag moved {induced:e}",
            k + 1
        );
        assert!((t[k].point.alpha - t[0].point.alpha).abs() <= 1e-13);
        // Beta and the rates are trimmed to zero: round-off only.
        let w = t[k].point.wrot;
        assert!(t[k].point.beta.abs() <= 1e-12);
        assert!(
            w.x.abs().max(w.y.abs()).max(w.z.abs()) <= 1e-20,
            "X {}: {w:?}",
            k + 1
        );
    }
}

/// Without the item the second ST keeps the old drag: the replay fails.
#[test]
#[should_panic(expected = "bd-re-cd X 2")]
fn a_missing_cdo_change_is_caught() {
    replay(false);
}
