//! T777: moving the CG inside one session, against AVL. Two recorded bd
//! sessions (`tests/data/refreset/<name>.keys` and `.log`, plain AVL 3.52)
//! execute run case 1 (X_cg 3.4) and print its ST, move X_cg to 3.0, then
//! execute and print the ST again:
//!
//! - `bd-m` moves it in the `M` menu (`PARMOD`), which sets only the run
//!   case's X_cg: the bodies' setup keeps the first case's reference point
//!   (`LSRD` stays true, the quirk T098 found).
//! - `bd-re` moves it in OPER's `RE` menu, whose `X`, `Y` and `Z` items set
//!   `LSRD` false: the bodies' setup is rebuilt about the new point.
//!
//! The two second STs differ only in the rate derivatives (and the spiral
//! parameter built from them). RAVL's session gives AVL's ST, to every
//! printed digit, after each X: without a reset for `bd-m`, after
//! `Session::reset_body_setup` for `bd-re`.

mod common;

use common::{load_case, unsigned_zeros};
use ravl_aero::listings::{Listing, SolvedState};
use ravl_aero::{AxisOptions, Session, TRIM_ITERATIONS, case_constraints};
use ravl_testdata::workspace_root;

const FT_HEAD: &str = " Vortex Lattice Output -- Total Forces";
const NEXT: &str = " Operation of run case";

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/refreset/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The lines of a listing from the "Vortex Lattice Output" line on, up to
/// the next OPER menu (or the end), trailing blank lines dropped.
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

/// Each ST a log printed to the screen (after its file-name prompt).
fn logged_st(log: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = log.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("Enter filename, or <return> for screen output"))
        .map(|(i, _)| block(lines[i + 1..].iter().copied()))
        .collect()
}

fn unsigned(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| unsigned_zeros(l)).collect()
}

/// The recorded keys, and what AVL printed: the same first ST, and second
/// STs that differ only where the bodies' setup enters.
#[test]
fn only_the_re_menu_rebuilds_the_body_setup() {
    assert_eq!(
        read("bd-m.keys"),
        "oper\nx\nst\n\nm\nx 3.0\n\nx\nst\n\n\nquit\n"
    );
    assert_eq!(
        read("bd-re.keys"),
        "oper\nx\nst\n\nre\nx 3.0\n\nx\nst\n\n\nquit\n"
    );
    let m = logged_st(&read("bd-m.log"));
    let re = logged_st(&read("bd-re.log"));
    assert_eq!((m.len(), re.len()), (2, 2));
    assert_eq!(m[0], re[0]);
    assert!(m[1].iter().any(|l| l.contains("Xref =  3.0000")));
    assert_eq!(m[1].len(), re[1].len());
    let differ: Vec<&str> = m[1]
        .iter()
        .zip(&re[1])
        .filter(|(a, b)| unsigned_zeros(a) != unsigned_zeros(b))
        .map(|(a, _)| a.split('|').next().unwrap().trim())
        .collect();
    // The rate columns (p, q, r) of every force and moment row, and the
    // spiral parameter.
    assert_eq!(
        differ,
        [
            "z' force CL",
            "y  force CY",
            "x  force CD",
            "x' mom.  Cl'",
            "y  mom.  Cm",
            "z' mom.  Cn'",
            "Clb Cnr / Clr Cnb  =   1.505120    (  > 1 if spirally stable )"
        ]
    );
}

/// RAVL's session against each recorded one.
fn replay(name: &str, reset: bool) -> usize {
    let (case, mesh) = load_case("bd");
    let logged = logged_st(&read(&format!("{name}.log")));
    let mut run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    assert_eq!(run.xyz_ref[0], 3.4);
    let mut session = Session::new();
    let mut lines = 0;
    for (k, avl) in logged.iter().enumerate() {
        if k == 1 {
            // M or RE: X_cg 3.0.
            run.xyz_ref[0] = 3.0;
            if reset {
                session.reset_body_setup();
            }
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
        assert_eq!(unsigned(&ours), unsigned(avl), "{name} X {}", k + 1);
        lines += ours.len();
    }
    lines
}

#[test]
fn the_m_menu_keeps_the_body_setup() {
    assert_eq!(replay("bd-m", false), 2 * 69);
}

#[test]
fn the_re_menu_rebuilds_it() {
    assert_eq!(replay("bd-re", true), 2 * 69);
}

/// The ST check can fail: without the reset, RAVL does not print the
/// `RE` session's second ST.
#[test]
#[should_panic(expected = "bd-re X 2")]
fn a_missing_reset_is_caught() {
    replay("bd-re", false);
}
