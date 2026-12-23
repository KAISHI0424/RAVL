//! T778: Mach number changes inside one session, against AVL. A recorded
//! b737 session (`tests/data/machchange/b737-mach.keys` and `.log`, plain
//! AVL 3.52) executes run case 1 at Mach 0.7, sets Mach 0.5 in the `M`
//! menu and executes again, then sets Mach 0.7 and executes a third time,
//! printing the ST after each X. `EXEC` sees the Mach number change and
//! rebuilds the influence matrices, the bodies' setup and the velocity
//! matrices (`LAIC`, `LSRD`, `LVEL`).
//!
//! VOLAR's session, which keys its kept setup by the Mach number, gives
//! AVL's steps (round-off steps excepted), FT and ST to every printed digit
//! for all three X, and builds a new setup for each Mach change (two
//! rebuilds after the first build); an X at an unchanged Mach number keeps
//! the setup.

mod common;

use common::{load_case, unsigned_zeros};
use std::sync::Arc;

use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{AxisOptions, Prepared, Session, TRIM_ITERATIONS, case_constraints, trim_listing};
use volar_testdata::{GLIBC_MATH, workspace_root};

/// A printed step that is round-off on both sides.
const NOISE: f64 = 1e-9;
const FT_HEAD: &str = " Vortex Lattice Output -- Total Forces";
const RULE: &str = " ---------------------------------------------------------------";
const NEXT: &str = " Operation of run case";

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/machchange/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// One X of the log: its steps, the FT it printed and the ST printed
/// after it.
struct Logged {
    steps: Vec<String>,
    ft: Vec<String>,
    st: Vec<String>,
}

/// The lines from the "Vortex Lattice Output" line up to the next OPER
/// menu, trailing blank lines dropped.
fn block<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = lines
        .skip_while(|l| *l != FT_HEAD)
        .take_while(|l| !l.starts_with(NEXT))
        .map(str::to_string)
        .collect();
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out
}

fn logged(log: &str) -> Vec<Logged> {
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
        let ft: Vec<String> = lines[at + 1..]
            .iter()
            .take_while(|s| **s != RULE)
            .map(|s| s.to_string())
            .collect();
        let prompt = (at..lines.len())
            .find(|&j| lines[j].starts_with("Enter filename, or <return> for screen output"))
            .unwrap();
        let st = block(lines[prompt + 1..].iter().copied());
        out.push(Logged { steps, ft, st });
    }
    out
}

fn unsigned<S: AsRef<str>>(lines: &[S]) -> Vec<String> {
    lines.iter().map(|l| unsigned_zeros(l.as_ref())).collect()
}

/// VOLAR's printed steps against AVL's. Returns (numbers, round-off).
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

/// The recorded keys and what AVL printed: three trims at Mach 0.7, 0.5
/// and 0.7, the last two FT and ST equal but for the signs of round-off
/// zeros (the same trim, reached from another start).
#[test]
fn avl_trims_at_each_mach_number() {
    assert_eq!(
        read("b737-mach.keys"),
        "oper\nx\nst\n\nm\nmn 0.5\n\nx\nst\n\nm\nmn 0.7\n\nx\nst\n\n\nquit\n"
    );
    let x = logged(&read("b737-mach.log"));
    assert_eq!(x.len(), 3);
    for (k, mach) in ["0.700", "0.500", "0.700"].iter().enumerate() {
        let line = format!("  Mach  =     {mach}");
        assert!(x[k].ft.iter().any(|l| l.starts_with(&line)), "X {}", k + 1);
        assert!(x[k].st.iter().any(|l| l.starts_with(&line)), "X {}", k + 1);
    }
    assert_ne!(unsigned(&x[0].ft), unsigned(&x[1].ft));
    assert_eq!(unsigned(&x[0].ft), unsigned(&x[2].ft));
    assert_eq!(unsigned(&x[0].st), unsigned(&x[2].st));
}

#[test]
fn a_session_follows_avl_across_mach_changes() {
    let (case, mesh) = load_case("b737");
    let names: Vec<Vec<u8>> = case
        .avl
        .control_names()
        .iter()
        .map(|n| n.as_bytes().to_vec())
        .collect();
    let names: Vec<&[u8]> = names.iter().map(Vec::as_slice).collect();
    let logged = logged(&read("b737-mach.log"));
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    assert_eq!(run.mach, 0.7);
    let deldes = vec![0.0; mesh.n_designs];
    let axes = AxisOptions::default();
    let mut session = Session::new();
    let mut setups: Vec<Arc<Prepared>> = Vec::new();
    let (mut numbers, mut noise, mut lines) = (0, 0, 0);
    for (k, (mach, avl)) in [0.7, 0.5, 0.7].iter().zip(&logged).enumerate() {
        let what = format!("X {} (Mach {mach})", k + 1);
        run.mach = *mach;
        let t = session
            .exec(&case.avl, &mesh, &run, &deldes, TRIM_ITERATIONS, axes)
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        let listing = String::from_utf8(trim_listing(&names, &t.steps)).unwrap();
        let (n, z) = compare_steps(&what, &listing, &avl.steps);
        numbers += n;
        noise += z;
        let state = SolvedState {
            case: &case,
            mesh: &mesh,
            point: &t.point,
            solution: &t.solution,
            run_case: 0,
            axes,
        };
        let ft_text = state.text(Listing::Ft);
        let ft: Vec<&str> = ft_text
            .lines()
            .skip_while(|l| *l != FT_HEAD)
            .take_while(|l| *l != RULE)
            .collect();
        assert_eq!(unsigned(&ft), unsigned(&avl.ft), "{what}: FT");
        let st_text = state.text(Listing::St);
        let st = block(st_text.lines());
        assert_eq!(unsigned(&st), unsigned(&avl.st), "{what}: ST");
        lines += ft.len() + st.len();
        let kept = session.kept_setup().expect("a setup is kept");
        assert!(kept.serves(&t.point), "{what}");
        setups.push(kept);
    }
    eprintln!("{numbers} printed steps ({noise} round-off), {lines} FT and ST lines");
    assert_eq!((numbers, lines), (90, 318));
    if GLIBC_MATH {
        assert_eq!(noise, 72);
    }
    // A new setup for each Mach change: three setups, two rebuilds (the
    // setups are held here, so none is freed and its memory reused).
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        assert!(!Arc::ptr_eq(&setups[a], &setups[b]), "setups {a} and {b}");
    }
    // Another X at Mach 0.7 keeps the setup.
    session
        .exec(&case.avl, &mesh, &run, &deldes, TRIM_ITERATIONS, axes)
        .unwrap();
    assert!(Arc::ptr_eq(&session.kept_setup().unwrap(), &setups[2]));
}
