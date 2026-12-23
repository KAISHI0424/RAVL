//! T776: OPER's `I` against AVL. A recorded plane session
//! (`tests/data/operi/plane-x-i-x.keys` and `.log`, plain AVL 3.52) runs
//! X (run case 1, CL 0.39051), sets CL 0.8 and runs X again (starting from
//! the first trim), then clears the state with `I` (ALFA, BETA, WROT,
//! DELCON and DELDES zeroed) and runs X a third time. A second recording
//! (`plane-fresh`) runs only the CL 0.8 X, from AVL's zero start.
//!
//! AVL's third X prints the same lines as the fresh one, byte for byte,
//! and other lines than its second. VOLAR's session with
//! `Session::clear_state` gives AVL's steps (round-off steps excepted) and
//! AVL's FT after every X, and its third trim equals a fresh session's
//! trim bit for bit.

mod common;

use common::{load_case, unsigned_zeros};
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{AxisOptions, Session, TRIM_ITERATIONS, Trimmed, case_constraints, trim_listing};
use volar_testdata::{GLIBC_MATH, workspace_root};

/// A printed step that is round-off on both sides.
const NOISE: f64 = 1e-9;
const FT_HEAD: &str = " Vortex Lattice Output -- Total Forces";
const RULE: &str = " ---------------------------------------------------------------";

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/operi/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// Each X of a log: its step lines and the FT it printed (from the
/// "Vortex Lattice Output" line to the rule after it).
fn logged(log: &str) -> Vec<(Vec<String>, Vec<String>)> {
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
        let at = i + 1 + steps.len();
        assert_eq!(lines[at], RULE);
        assert_eq!(lines[at + 1], FT_HEAD);
        let ft: Vec<String> = lines[at + 1..]
            .iter()
            .take_while(|s| **s != RULE)
            .map(|s| s.to_string())
            .collect();
        out.push((steps, ft));
    }
    out
}

/// The control names, as `trim_listing` takes them.
fn names(case: &volar_io::case::Case) -> Vec<Vec<u8>> {
    case.avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect()
}

/// VOLAR's printed steps against AVL's: the same lines, every number equal
/// as printed unless both are round-off. Returns (numbers, round-off).
fn compare_steps(what: &str, ours: &str, avl: &[String]) -> (usize, usize) {
    let ours: Vec<&str> = ours.lines().skip(1).collect();
    assert_eq!(ours.len(), avl.len(), "{what}: iterations");
    let (mut numbers, mut noise) = (0, 0);
    for (o, l) in ours.iter().zip(avl) {
        assert_eq!((o.len(), &o[..4]), (l.len(), &l[..4]), "{what}");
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
                assert_eq!(a, b, "{what}: {o} vs {l}");
            }
        }
    }
    (numbers, noise)
}

/// The recorded keys, and AVL's own result: the X after `I` prints what a
/// fresh session prints, byte for byte, and not what the X before it did.
#[test]
fn avl_restarts_from_zero_after_i() {
    assert_eq!(
        read("plane-x-i-x.keys"),
        "oper\nx\na c 0.8\nx\ni\nx\n\nquit\n"
    );
    assert_eq!(read("plane-fresh.keys"), "oper\na c 0.8\nx\n\nquit\n");
    let session = logged(&read("plane-x-i-x.log"));
    let fresh = logged(&read("plane-fresh.log"));
    assert_eq!((session.len(), fresh.len()), (3, 1));
    assert_eq!(session[2], fresh[0]);
    assert_ne!(session[1].0, session[2].0);
    // The two CL 0.8 trims end at the same state (the FT's printed
    // digits); only the signs of round-off zeros differ.
    let unsigned = |ft: &[String]| ft.iter().map(|l| unsigned_zeros(l)).collect::<Vec<_>>();
    assert_ne!(session[1].1, session[2].1);
    assert_eq!(unsigned(&session[1].1), unsigned(&session[2].1));
    assert_eq!(
        session.iter().map(|x| x.0.len()).collect::<Vec<_>>(),
        [3, 3, 3]
    );
}

/// The FT VOLAR prints for a trim, its negative zeros made positive (AVL's
/// round-off signs), and AVL's.
fn compare_ft(
    what: &str,
    case: &volar_io::case::Case,
    mesh: &volar_geom::mesh::Mesh,
    t: &Trimmed,
    avl: &[String],
) {
    let state = SolvedState {
        case,
        mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: 0,
        axes: AxisOptions::default(),
    };
    let text = state.text(Listing::Ft);
    let ours: Vec<String> = text
        .lines()
        .skip_while(|l| *l != FT_HEAD)
        .take_while(|l| *l != RULE)
        .map(unsigned_zeros)
        .collect();
    let avl: Vec<String> = avl.iter().map(|l| unsigned_zeros(l)).collect();
    assert_eq!(ours, avl, "{what}: FT");
}

#[test]
fn clear_state_gives_avls_session() {
    let (case, mesh) = load_case("plane");
    let names = names(&case);
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let logged = logged(&read("plane-x-i-x.log"));
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    assert_eq!(run.icon, [6, 2, 3, 4, 5, 8, 9, 10], "plane's case 1");
    let mut session = Session::new();
    let x = |session: &mut Session, run: &volar_aero::RunConstraints| {
        session
            .exec(
                &case.avl,
                &mesh,
                run,
                &[],
                TRIM_ITERATIONS,
                AxisOptions::default(),
            )
            .unwrap()
    };
    let first = x(&mut session, &run);
    run.conval[5] = 0.8;
    let second = x(&mut session, &run);
    session.clear_state();
    let start = session.start(&run, mesh.n_controls);
    assert_eq!(
        (start.alpha, start.beta, start.wrot, start.delcon.clone()),
        (0.0, 0.0, volar_geom::Vec3::new(0.0, 0.0, 0.0), vec![0.0; 3]),
        "I clears the state"
    );
    let third = x(&mut session, &run);
    let (mut numbers, mut noise) = (0, 0);
    for (k, (t, (steps, ft))) in [&first, &second, &third].iter().zip(&logged).enumerate() {
        let what = format!("X {}", k + 1);
        let listing = String::from_utf8(trim_listing(&names, &t.steps)).unwrap();
        let (n, z) = compare_steps(&what, &listing, steps);
        numbers += n;
        noise += z;
        compare_ft(&what, &case, &mesh, t, ft);
    }
    eprintln!("{numbers} printed steps, {noise} round-off");
    assert_eq!(numbers, 72);
    // Which steps are round-off on both sides depends on the math library.
    if GLIBC_MATH {
        assert_eq!(noise, 56);
    }
    // After I the trim is a fresh session's, bit for bit; without I it
    // starts from the second trim's state and converges at once.
    let fresh = x(&mut Session::new(), &run);
    assert_eq!(third, fresh);
    assert_ne!(second.steps, third.steps);
    let again = x(&mut session, &run);
    assert_eq!(again.steps.len(), 1, "no I: already trimmed");
}

/// The step check can fail: the X after `I` does not print the steps of
/// the X before it.
#[test]
#[should_panic(expected = " vs ")]
fn a_wrong_listing_is_caught() {
    let (case, mesh) = load_case("plane");
    let names = names(&case);
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let logged = logged(&read("plane-x-i-x.log"));
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    run.conval[5] = 0.8;
    let t = Session::new()
        .exec(
            &case.avl,
            &mesh,
            &run,
            &[],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap();
    let listing = String::from_utf8(trim_listing(&names, &t.steps)).unwrap();
    compare_steps("fresh", &listing, &logged[2].0);
    compare_steps("fresh against X 2", &listing, &logged[1].0);
}
