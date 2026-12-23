//! T752: `XX`, every run case in order. Recorded sessions of plain AVL 3.52
//! (`tests/data/xx/<name>.keys` and `.log`: OPER, XX) for vanilla, bd,
//! supra and b737: VOLAR's `Session::execute_all` gives each case's
//! iteration listing (round-off steps excepted) and the state the case's
//! reference FT output prints. A run case with a shared constraint is
//! skipped with AVL's message (T333's plane session).

mod common;

use common::{DTR, load_case, printed_point};
use volar_aero::{AxisOptions, CaseOutcome, Session, trim_listing};
use volar_geom::input::shared_constraint_message;
use volar_io::case::RunFile;
use volar_testdata::{GLIBC_MATH, reference_case, workspace_root};

const NOISE: f64 = 1e-9;

/// Each EXEC's step lines in a log.
fn blocks(log: &str) -> Vec<Vec<String>> {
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

#[test]
fn xx_runs_every_case_as_avl_does() {
    let (mut cases, mut iterations, mut numbers, mut noise) = (0, 0, 0, 0);
    for name in ["vanilla", "bd", "supra", "b737"] {
        let (case, mesh) = load_case(name);
        let log =
            std::fs::read_to_string(workspace_root().join(format!("tests/data/xx/{name}.log")))
                .unwrap()
                .replace("\r\n", "\n");
        let logged = blocks(&log);
        let names: Vec<Vec<u8>> = case
            .avl
            .control_names()
            .iter()
            .map(|n| n.as_bytes().to_vec())
            .collect();
        let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
        let outcomes = Session::new()
            .execute_all(
                &case.avl,
                &mesh,
                &case.run,
                &vec![0.0; mesh.n_designs],
                AxisOptions::default(),
            )
            .unwrap();
        assert_eq!(outcomes.len(), logged.len(), "{name}");
        let reference = reference_case(name).unwrap();
        for (ir, (o, lines)) in outcomes.iter().zip(&logged).enumerate() {
            let what = format!("{name} case {}", ir + 1);
            let CaseOutcome::Trimmed(t) = o else {
                panic!("{what}: {o:?}");
            };
            let listing = String::from_utf8(trim_listing(&names, &t.steps)).unwrap();
            let ours: Vec<&str> = listing.lines().skip(1).collect();
            assert_eq!(ours.len(), lines.len(), "{what}: iterations");
            for (a_line, b_line) in ours.iter().zip(lines) {
                assert_eq!(a_line.len(), b_line.len(), "{what}");
                assert_eq!(&a_line[..4], &b_line[..4], "{what}");
                for (a, b) in a_line.as_bytes()[4..]
                    .chunks(11)
                    .zip(b_line.as_bytes()[4..].chunks(11))
                {
                    let (a, b) = (
                        std::str::from_utf8(a).unwrap(),
                        std::str::from_utf8(b).unwrap(),
                    );
                    let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
                    numbers += 1;
                    if x.abs() < NOISE && y.abs() < NOISE {
                        noise += 1;
                    } else if GLIBC_MATH {
                        assert_eq!(a, b, "{what}: {a_line} vs {b_line}");
                    } else if a != b {
                        // Off glibc a printed step may round to the next
                        // value of its last digit (Kaishi, 2026-12-11, as
                        // in trim_loop.rs).
                        assert!(last_digit_apart(a, b), "{what}: {a_line} vs {b_line}");
                    }
                }
            }
            // The state, as the case's FT output (written by X in the
            // reference session) prints it.
            let w = printed_point(&case, &reference.forces[ir], ir, &what);
            let p = &t.point;
            let ours = [p.alpha / DTR, p.beta / DTR, p.wrot.x, p.wrot.y, p.wrot.z];
            let want = [w.alpha / DTR, w.beta / DTR, w.wrot.x, w.wrot.y, w.wrot.z];
            for (a, b) in ours
                .iter()
                .chain(&p.delcon)
                .zip(want.iter().chain(&w.delcon))
            {
                assert!(
                    (a - b).abs() <= 1e-10 * b.abs().max(1.0),
                    "{what}: {a:e} vs {b:e}"
                );
            }
            cases += 1;
            iterations += t.steps.len();
        }
    }
    eprintln!(
        "{cases} cases, {iterations} iterations, {numbers} printed steps ({noise} round-off)"
    );
    assert_eq!((cases, iterations, numbers), (18, 60, 491));
}

/// A shared constraint: XX skips the case with AVL's three lines and
/// executes nothing (T333's recorded plane session, beta driven by CL).
#[test]
fn xx_skips_a_shared_constraint() {
    let (case, mesh) = load_case("plane");
    let mut run = case.run.clone();
    let RunFile::Read { tables, .. } = &mut run else {
        panic!("plane has a .run file");
    };
    tables.icon[0][1] = 6;
    tables.conval[0][5] = 0.5;
    let mut session = Session::new();
    let before = session.clone();
    let outcomes = session
        .execute_all(&case.avl, &mesh, &run, &[], AxisOptions::default())
        .unwrap();
    assert_eq!(outcomes, [CaseOutcome::SharedConstraint]);
    assert_eq!(session, before, "nothing executed");
    let log = std::fs::read_to_string(workspace_root().join("tests/data/conset/plane-shared.log"))
        .unwrap()
        .replace("\r\n", "\n");
    assert_eq!(log.matches(&shared_constraint_message(1)).count(), 1);
}

/// Whether two of AVL's `E11.3` numbers (`0.ddd E±ee`) are at most one
/// unit of the last printed digit apart, carries included (as in
/// trim_loop.rs).
fn last_digit_apart(a: &str, b: &str) -> bool {
    let unit = |t: &str| {
        let e: i32 = t.trim().rsplit('E').next().unwrap().parse().unwrap();
        10f64.powi(e - 3)
    };
    let (x, y): (f64, f64) = (a.trim().parse().unwrap(), b.trim().parse().unwrap());
    (x - y).abs() <= 1.000_001 * unit(a).max(unit(b))
}

#[test]
fn last_digit_apart_accepts_one_unit_only() {
    assert!(last_digit_apart("  0.858E-08", "  0.857E-08"));
    assert!(last_digit_apart("  0.100E-07", "  0.999E-08"));
    assert!(!last_digit_apart("  0.859E-08", "  0.857E-08"));
    assert!(!last_digit_apart("  0.858E-08", " -0.858E-08"));
}
