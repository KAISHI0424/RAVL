//! T2751: what the alpha-dot terms of the wing-to-tail lag (the default
//! `COMPONENT` pairs, the beta-dot terms off) do to the short period of
//! plane, supra and bd at their run case 1; T2674's companion.
//!
//! The textbook line lets the airplane pitch exactly as fast as its angle
//! of attack grows, `α̇ = q`, so the pitch equation gets the extra damping
//! `M_α̇ / Iyy`, half of which moves the root:
//! `Δσ = Cm_α̇ q S c² / (4 V Iyy)`, with `Cm_α̇` per `α̇ c / 2V`.
//!
//! Findings:
//! - The damping rises on every sample, by 5.8% (plane), 4.8% (supra) and
//!   3.5% (bd) of its own size, and the damping ratio with it.
//! - The line is 1.34 (plane), 2.24 (supra) and 4.16 (bd) times the
//!   change, far outside the row's 15%. Two things it leaves out explain
//!   it, both large on airplanes this light for their size:
//!   - Pitching at rate `q` also lifts (`Z_q`), so the angle of attack
//!     grows at only 0.86, 0.68 and 0.52 of `q`.
//!   - The tail's late downwash lifts too (`Z_α̇`), which lightens the
//!     plunge damping: 0.11, 0.32 and 0.74 of the change, against it.
//! - The two equations of the short period (plunge and pitch) hold both:
//!   half the change of their trace is 0.3%, 7.4% and 11.5% above the
//!   change, inside the 15%.
//! - To first order in the terms' matrix `E` the root of the whole system
//!   moves by `λ wᴴ E v`, 1.2%, 2.9% and 5.4% above the change.
//! - b737 has all its surfaces in one `COMPONENT`, so no pair and no change.

mod common;

use volar_aero::lag::rate_terms;
use volar_aero::modeanim::MODE_ITERATIONS;
use volar_aero::{AxisOptions, Prepared, Session, case_constraints, sys_inputs};
use volar_dyn::eigen::{Mode, eigenmodes, left_modes};
use volar_dyn::lagterms::{rate_matrix, with_rate_terms};
use volar_dyn::names::{ModeInfo, ModeName, mode_infos};
use volar_dyn::sysmat::{NSYS, ip, je, sysmat};
use volar_io::case::RunFile;

struct Want {
    name: &'static str,
    /// The change of the root's real part, 1/s.
    change: f64,
    /// Over the change: the textbook line, half the change of the plunge
    /// and pitch block's trace, its `M_α̇` part and its `Z_α̇` part (both
    /// to first order), and `λ wᴴ E v`.
    ratios: [f64; 5],
    /// `α̇ / q` of a pitch rate alone: `A_wq / V`.
    follows: f64,
    /// The damping ratio without and with the terms.
    zeta: [f64; 2],
}

#[test]
fn the_tail_lag_damps_the_short_period() {
    let cases = [
        Want {
            name: "plane",
            change: -4.07288e-1,
            ratios: [1.3365, 1.0034, 1.1302, -0.1148, 1.0121],
            follows: 0.8555,
            zeta: [0.723309, 0.769760],
        },
        Want {
            name: "supra",
            change: -4.63306e-1,
            ratios: [2.2383, 1.0743, 1.4167, -0.3232, 1.0294],
            follows: 0.6783,
            zeta: [0.924344, 0.987683],
        },
        Want {
            name: "bd",
            change: -3.79062e-1,
            ratios: [4.1624, 1.1151, 1.9073, -0.7429, 1.0541],
            follows: 0.5182,
            zeta: [0.933604, 0.995842],
        },
    ];
    for want in &cases {
        let name = want.name;
        let (inp, terms) = case_terms(name);
        let base = sysmat(&inp).unwrap();
        let (modes, k, before) = short_period(&base.a, &inp);
        let with = with_rate_terms(&base, &inp, &terms).unwrap();
        let (after_modes, after_k, after) = short_period(&with.a, &inp);
        let root = modes[k].value;
        let change = after_modes[after_k].value.re - root.re;

        let unitl = inp.unitl;
        let vee = inp.parval[ip::VEE];
        let (rho, iyy) = (inp.parval[ip::RHO], inp.parval[ip::IXX + 1]);
        let (s, c) = (inp.sref * unitl * unitl, inp.cref * unitl);
        let line = terms.cm_alpha[1] * 0.5 * rho * vee * vee * s * c * c / (4.0 * vee * iyy);

        let e = rate_matrix(&inp, &terms);
        let (a, a1) = (&base.a, &with.a);
        let trace = |a: &[[f64; NSYS]; NSYS]| a[je::W][je::W] + a[je::Q][je::Q];
        let block = 0.5 * (trace(a1) - trace(a));
        let pitch = 0.5 * e[je::Q][je::W] * a[je::W][je::Q];
        let plunge = 0.5 * e[je::W][je::W] * a[je::W][je::W];

        let left = left_modes(a, &modes).unwrap();
        let (w, v) = (&left[k].vector, &modes[k].vector);
        let (mut re, mut im) = (0.0, 0.0);
        for (row, w) in e.iter().zip(w) {
            for (e, v) in row.iter().zip(v) {
                re += e * (w.re * v.re + w.im * v.im);
                im += e * (w.re * v.im - w.im * v.re);
            }
        }
        let whole = root.re * re - root.im * im;

        let ratios = [line, block, pitch, plunge, whole].map(|x| x / change);
        let follows = a[je::W][je::Q].abs() / vee;
        let zeta = [before.damping_ratio, after.damping_ratio];
        println!(
            "{name:<6} change {change:.5e} ({:.2}%), ratios {ratios:.4?}, follows {follows:.4}, zeta {zeta:.6?}",
            100.0 * change / root.re
        );
        assert!(terms.cm_alpha[1] < 0.0 && change < 0.0, "{name}");
        assert!(zeta[1] > zeta[0], "{name}: {zeta:?}");
        assert!((ratios[1] - 1.0).abs() < 0.15, "{name}: {ratios:?}");
        assert!(
            (change / want.change - 1.0).abs() < 1e-4,
            "{name}: {change:e}"
        );
        for (got, want) in ratios.iter().zip(&want.ratios) {
            assert!((got - want).abs() < 1e-4, "{name}: {ratios:?}");
        }
        assert!((follows - want.follows).abs() < 1e-4, "{name}: {follows}");
        for (got, want) in zeta.iter().zip(&want.zeta) {
            assert!((got - want).abs() < 1e-6, "{name}: {zeta:?}");
        }
    }
    let (_, terms) = case_terms("b737");
    assert_eq!((terms.cf_alpha, terms.cm_alpha), ([0.0; 3], [0.0; 3]));
}

/// Run case 1 of sample `name` trimmed as MODE trims it: SYSMAT's inputs
/// and the alpha-dot terms.
fn case_terms(name: &str) -> (volar_dyn::sysmat::SysInputs, volar_dyn::lagterms::RateTerms) {
    let (case, mesh) = common::load_case(name);
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("{name} has a .run file");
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
    let inp = sys_inputs(&case.avl, &mesh, tables.parval[0], unitl, &t.solution);
    let p = &t.point;
    let prep = Prepared::new(&case.avl, &mesh, p.mach, p.xyz_ref, p.xyz_ref).unwrap();
    let mut terms = rate_terms(&prep, &case.avl, &mesh, p, &deldes).unwrap();
    terms.cf_beta = [0.0; 3];
    terms.cm_beta = [0.0; 3];
    (inp, terms)
}

/// The modes of `a`, the short period's place among them (the root above
/// the real axis) and its numbers.
fn short_period(
    a: &[[f64; NSYS]; NSYS],
    inp: &volar_dyn::sysmat::SysInputs,
) -> (Vec<Mode>, usize, ModeInfo) {
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(a, vee, inp.bref, inp.unitl).unwrap();
    let infos = mode_infos(&modes, vee);
    let k = (0..modes.len())
        .find(|&k| infos[k].name == ModeName::ShortPeriod && modes[k].value.im > 0.0)
        .expect("a short period");
    (modes, k, infos[k])
}
