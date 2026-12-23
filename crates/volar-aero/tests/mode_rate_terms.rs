//! T1065: OPER's `O` menu VOLAR item `RT` makes MODE's `N` and `C` build
//! the system with the alpha-dot and beta-dot terms
//! (`volar_dyn::lagterms::with_rate_terms`, T1024).
//!
//! - Off (the default): MODE's text with `RT` toggled on and off again
//!   equals the text of a session that never touched it, byte for byte,
//!   with no VOLAR line.
//! - On, plane's `N` listing on run case 1: one VOLAR line says so, and
//!   every printed eigenvalue equals, to its printed digits, the
//!   eigenvalues of SYSMAT's system with plane's rate terms built in this
//!   process (`rate_terms_sysmat.rs`' system: the short period moves from
//!   -7.06 +- 6.74i towards more damping); `C` too (APPMAT's system).
//! - The `O` listing names `RT` only while it is on.

mod common;

use volar_aero::lag::rate_terms;
use volar_aero::modeanim::MODE_ITERATIONS;
use volar_aero::modesolve::RATE_TERMS_NOTE;
use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::options::{OperOptions, options_listing, options_menu};
use volar_aero::{AxisOptions, Prepared, Session, case_constraints, sys_inputs};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::lagterms::with_rate_terms;
use volar_dyn::modemenu::{ModeContext, ModeSession, mode_session};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{appmat, ip, sysmat};
use volar_io::case::RunFile;
use volar_io::run::tables::UnitNames;

/// OPER with `oper_keys` (options and solver present), then MODE with
/// `mode_keys` on plane's run cases: MODE's text.
fn session(oper_keys: &str, mode_keys: &str) -> String {
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("plane has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mut options = OperOptions::new(&case.avl);
    let mut solver = OperSolver::new(case.clone(), mesh);
    let (mut irun, mut irune) = (1, 0);
    {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        let (_, end) = oper_session(&mut cx, oper_keys.lines());
        assert_eq!(end, Ok(()), "{oper_keys:?}");
    }
    let mut s = ModeSession::default();
    let mut cx = ModeContext {
        tables: &mut tables,
        irun: &mut irun,
        units: &units,
        fildef: "plane",
        solver: Some(&mut solver),
    };
    let (text, end) = mode_session(&mut s, &mut cx, mode_keys.lines(), |_| unreachable!());
    assert_eq!(end, Ok(()), "{mode_keys:?}");
    text
}

/// The eigenvalues of the listing's mode lines, with their printed
/// tokens.
fn printed_modes(text: &str) -> Vec<[(f64, String); 2]> {
    text.lines()
        .filter(|l| l.starts_with("  mode"))
        .map(|l| {
            let n: Vec<(f64, String)> = l[9..]
                .split_whitespace()
                .map(|t| (t.parse::<f64>().unwrap(), t.to_string()))
                .collect();
            assert_eq!(n.len(), 2, "{l}");
            [n[0].clone(), n[1].clone()]
        })
        .collect()
}

/// Plane's run case 1 trimmed as MODE trims it, and the eigenvalues of
/// its system (APPMAT's when `approximate`) with the rate terms; and the
/// short period of that system.
fn in_process(approximate: bool) -> (Vec<volar_dyn::eigen::Mode>, usize) {
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    let deldes = vec![0.0; mesh.n_designs];
    let run = case_constraints(&case.run, &case.avl.header, mesh.n_controls, 0).unwrap();
    let t = Session::new()
        .exec(
            &case.avl,
            &mesh,
            &run,
            &deldes,
            MODE_ITERATIONS,
            AxisOptions::default(),
        )
        .unwrap();
    let unitl = case.mass.as_ref().unwrap().length_unit.value;
    // EXEC's converged values in PARVAL do not enter SYSMAT.
    let inp = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &t.solution);
    let full = sysmat(&inp).unwrap();
    let base = if approximate {
        // C after N: APPMAT with N's RSYS.
        appmat(&inp, full.r).unwrap()
    } else {
        full
    };
    let p = &t.point;
    let prep = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let terms = rate_terms(&prep, &case.avl, &mesh, p, &deldes).unwrap();
    let with = with_rate_terms(&base, &inp, &terms).unwrap();
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(&with.a, vee, inp.bref, inp.unitl).unwrap();
    let infos = mode_infos(&modes, vee);
    let sp = (0..modes.len())
        .filter(|&k| infos[k].name == ModeName::ShortPeriod && modes[k].value.im > 0.0)
        .max_by(|&a, &b| modes[a].value.im.total_cmp(&modes[b].value.im))
        .expect("a short period");
    (modes, sp)
}

/// Every printed eigenvalue equals one of `modes` to its printed digits,
/// each used once.
fn assert_listing(what: &str, printed: &[[(f64, String); 2]], modes: &[volar_dyn::eigen::Mode]) {
    assert_eq!(printed.len(), modes.len(), "{what}");
    let mut used = vec![false; modes.len()];
    for [(re, tre), (im, tim)] in printed {
        let (hre, him) = (
            0.5001 * common::last_digit(tre),
            0.5001 * common::last_digit(tim),
        );
        let k = (0..modes.len())
            .find(|&k| {
                !used[k]
                    && (modes[k].value.re - re).abs() <= hre
                    && (modes[k].value.im - im).abs() <= him
            })
            .unwrap_or_else(|| panic!("{what}: {tre} {tim} not among {modes:?}"));
        used[k] = true;
    }
}

#[test]
fn off_is_mode_as_today() {
    let plain = session("\n", "n\n\n");
    let toggled = session("o\nrt\nrt\n\n\n", "n\n\n");
    assert_eq!(toggled, plain);
    assert!(!plain.contains("VOLAR"));
    assert_eq!(printed_modes(&plain).len(), 8);
}

#[test]
fn on_n_and_c_list_the_system_with_rate_terms() {
    let plain = session("\n", "n\n\n");
    let text = session("o\nrt\n\n\n", "n\nc\n\n");
    assert_eq!(text.matches(RATE_TERMS_NOTE).count(), 2, "{text}");
    let printed = printed_modes(&text);
    assert_eq!(printed.len(), 16);
    let (full, sp) = in_process(false);
    assert_listing("N", &printed[..8], &full);
    let (approx, _) = in_process(true);
    assert_listing("C", &printed[8..], &approx);
    // The short period gains damping over the plain N listing's.
    let before = printed_modes(&plain);
    let plain_sp = before
        .iter()
        .find(|m| m[1].0 > 6.0)
        .expect("plain short period");
    assert!(full[sp].value.re < plain_sp[0].0 - 0.2, "{full:?}");
    // The note stands before each listing's first mode line.
    for (k, _) in text.match_indices(RATE_TERMS_NOTE) {
        assert!(text[k..].find("  mode 1:").is_some());
    }
}

#[test]
fn the_switch_in_the_options_menu() {
    let (case, _) = common::load_case("plane");
    let mut o = OperOptions::new(&case.avl);
    assert!(!o.rate_terms);
    let avl = options_listing(&o);
    let mut out = String::new();
    options_menu(&mut o, &mut ["rt", ""].into_iter(), &mut out).unwrap();
    assert!(o.rate_terms);
    assert!(
        out.contains("c>   VOLAR: MODE's system will include the alpha-dot and beta-dot terms\n")
    );
    assert_eq!(
        options_listing(&o),
        avl.clone() + "    RT rate terms in MODE's system (VOLAR):  T\n"
    );
    let mut out = String::new();
    options_menu(&mut o, &mut ["RT", ""].into_iter(), &mut out).unwrap();
    assert!(!o.rate_terms);
    assert!(
        out.contains(" VOLAR: MODE's system will not include the alpha-dot and beta-dot terms\n")
    );
    assert_eq!(options_listing(&o), avl);
}
