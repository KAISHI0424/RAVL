//! T780: the `O` menu's image-plane and core-size items inside one session,
//! against AVL. AVL's `Z`, `CC`, `CW` and `CS` set `LAIC`, `LSRD` and
//! `LVEL` false, so the next `X` builds the whole setup again (influence
//! matrices, unit solutions, velocity matrices and the bodies' setup about
//! the case's current reference point). Two recorded sessions
//! (`tests/data/optreset/<name>.keys` and `.log`, plain AVL 3.52):
//!
//! - `vanilla-cw`: run case 1 executed and its ST printed, then `o`,
//!   `cw 0.5`, and run case 1 executed and printed again (the elevator
//!   trims to 3.30 instead of 8.50).
//! - `bd-m-cw`: as `vanilla-cw` on bd, with X_cg moved to 3.0 in the `M`
//!   menu before the core change: the `M` move alone keeps the old body
//!   setup (T777), the `CW` item rebuilds it about 3.0.
//!
//! VOLAR's `Session` sees the file's new core size and does the same: every
//! printed digit of both STs.

mod common;

use std::sync::Arc;

use common::{load_case, logged_st, st_block, unsigned_zeros};
use volar_aero::listings::{Listing, SolvedState};
use volar_aero::{
    AxisOptions, RunConstraints, Session, TRIM_ITERATIONS, Trimmed, case_constraints,
};
use volar_geom::mesh::Mesh;
use volar_io::avl::VortexCore;
use volar_io::case::Case;
use volar_testdata::workspace_root;

fn read(name: &str) -> String {
    std::fs::read_to_string(workspace_root().join(format!("tests/data/optreset/{name}")))
        .unwrap()
        .replace("\r\n", "\n")
}

fn unsigned(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| unsigned_zeros(l)).collect()
}

fn run_case(case: &Case, mesh: &Mesh) -> RunConstraints {
    case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap()
}

fn exec(session: &mut Session, case: &Case, mesh: &Mesh, run: &RunConstraints) -> Trimmed {
    session
        .exec(
            &case.avl,
            mesh,
            run,
            &vec![0.0; mesh.n_designs],
            TRIM_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap()
}

fn st(case: &Case, mesh: &Mesh, t: &Trimmed) -> Vec<String> {
    let state = SolvedState {
        case,
        mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: 0,
        axes: AxisOptions::default(),
    };
    st_block(state.text(Listing::St).lines())
}

/// The file's core sizes after `cw 0.5`.
fn core_width(case: &mut Case, width: f64) {
    let core = case.avl.header.core.unwrap_or_default();
    case.avl.header.core = Some(VortexCore {
        width_factor: width,
        ..core
    });
}

/// VOLAR's session against a recorded one; `move_cg` moves X_cg to 3.0 in
/// the run file (the `M` menu) before the core change. Returns the lines
/// compared.
fn replay(sample: &str, name: &str, move_cg: bool) -> usize {
    let (mut case, mesh) = load_case(sample);
    let logged = logged_st(&read(&format!("{name}.log")));
    assert_eq!(logged.len(), 2);
    let mut run = run_case(&case, &mesh);
    let mut session = Session::new();
    let mut lines = 0;
    for (k, avl) in logged.iter().enumerate() {
        if k == 1 {
            if move_cg {
                assert_eq!(run.xyz_ref[0], 3.4);
                run.xyz_ref[0] = 3.0;
            }
            core_width(&mut case, 0.5);
        }
        let t = exec(&mut session, &case, &mesh, &run);
        let ours = st(&case, &mesh, &t);
        assert_eq!(unsigned(&ours), unsigned(avl), "{name} X {}", k + 1);
        lines += ours.len();
    }
    lines
}

/// The recorded keys, and what changed in AVL's output.
#[test]
fn the_recorded_sessions_change_the_core_width() {
    assert_eq!(
        read("vanilla-cw.keys"),
        "oper\nx\nst\n\no\ncw 0.5\n\nx\nst\n\n\nquit\n"
    );
    assert_eq!(
        read("bd-m-cw.keys"),
        "oper\nx\nst\n\nm\nx 3.0\n\no\ncw 0.5\n\nx\nst\n\n\nquit\n"
    );
    for name in ["vanilla-cw", "bd-m-cw"] {
        let log = read(&format!("{name}.log"));
        let width: Vec<&str> = log
            .lines()
            .filter_map(|l| l.strip_prefix("    CW core radius/stripwidth ratio:"))
            .map(str::trim)
            .collect();
        assert_eq!(width, ["2.00000", "0.50000"], "{name}");
    }
    let v = logged_st(&read("vanilla-cw.log"));
    let elevator = |st: &[String]| {
        st.iter()
            .find_map(|l| l.trim().strip_prefix("elevator        ="))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(
        (elevator(&v[0]), elevator(&v[1])),
        ("8.49872".into(), "3.30050".into())
    );
}

#[test]
fn a_core_change_rebuilds_the_setup_on_vanilla() {
    assert_eq!(replay("vanilla", "vanilla-cw", false), 2 * 71);
}

#[test]
fn a_core_change_rebuilds_the_body_setup_on_bd() {
    assert_eq!(replay("bd", "bd-m-cw", true), 2 * 69);
}

/// The second ST is not the first one's: the check can fail.
#[test]
#[should_panic(expected = "vanilla-cw X 2")]
fn a_missed_core_change_is_caught() {
    let (case, mesh) = load_case("vanilla");
    let logged = logged_st(&read("vanilla-cw.log"));
    let run = run_case(&case, &mesh);
    let mut session = Session::new();
    for (k, avl) in logged.iter().enumerate() {
        let t = exec(&mut session, &case, &mesh, &run);
        assert_eq!(
            unsigned(&st(&case, &mesh, &t)),
            unsigned(avl),
            "vanilla-cw X {}",
            k + 1
        );
    }
}

/// A kept setup serves the next case only with the same image planes and
/// core sizes: each `O` item that AVL resets on gives a new one, about the
/// case's own point; the same options keep it.
#[test]
fn a_kept_setup_is_refused_after_each_option() {
    type Change = fn(&mut Case);
    let changes: [(&str, Change); 5] = [
        ("cc", |c| {
            let core = c.avl.header.core.unwrap_or_default();
            c.avl.header.core = Some(VortexCore {
                chord_factor: 0.25,
                ..core
            });
        }),
        ("cw", |c| core_width(c, 0.5)),
        ("cs", |c| {
            let core = c.avl.header.core.unwrap_or_default();
            c.avl.header.core = Some(VortexCore {
                source_factor: -0.5,
                ..core
            });
        }),
        ("z flag", |c| {
            c.avl.header.izsym = 1;
            c.avl.header.zsym = -2.0;
        }),
        ("z plane", |c| {
            c.avl.header.izsym = 1;
            c.avl.header.zsym = -3.0;
        }),
    ];
    for sample in ["bd", "vanilla"] {
        for (what, change) in changes {
            let (mut case, mesh) = load_case(sample);
            if what == "z plane" {
                case.avl.header.izsym = 1;
                case.avl.header.zsym = -2.0;
            }
            let mut run = run_case(&case, &mesh);
            let mut session = Session::new();
            exec(&mut session, &case, &mesh, &run);
            let first = session.kept_setup().unwrap();
            exec(&mut session, &case, &mesh, &run);
            let same = session.kept_setup().unwrap();
            assert!(Arc::ptr_eq(&first, &same), "{sample} {what}: kept");
            // The M menu's move: the body setup point stays.
            run.xyz_ref[0] += 0.25;
            exec(&mut session, &case, &mesh, &run);
            let held = session.body_reference().unwrap();
            let moved_setup = session.kept_setup().unwrap();
            let mut moved = case.clone();
            change(&mut moved);
            // The same state with the setup dropped by hand.
            let mut twin = session.clone();
            twin.reset_body_setup();
            let t = exec(&mut session, &moved, &mesh, &run);
            let rebuilt = session.kept_setup().unwrap();
            assert!(
                !Arc::ptr_eq(&moved_setup, &rebuilt),
                "{sample} {what}: refused"
            );
            assert_eq!(
                session.body_reference().unwrap(),
                t.point.xyz_ref,
                "{sample} {what}: built about the case's point"
            );
            assert_ne!(held, t.point.xyz_ref, "{sample} {what}");
            // A session that dropped its setup by hand gives the same trim.
            let fresh = exec(&mut twin, &moved, &mesh, &run);
            assert!(
                fresh == t,
                "{sample} {what}: the rebuilt setup is a fresh one"
            );
            assert_eq!(session, twin);
        }
    }
}
