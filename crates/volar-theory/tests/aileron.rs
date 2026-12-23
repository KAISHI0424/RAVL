//! T432: aileron roll control power and adverse yaw. An antisymmetric
//! plain aileron (AVL `CONTROL` with `SgnDup` −1, hinge at 75% chord, outer
//! 40% of the span) on a flat rectangular wing against Prandtl's lifting
//! line with the thin-airfoil flap effectiveness of T431 as a step in the
//! section angle ([`lifting_line_rolling_moment`],
//! [`lifting_line_yawing_moment`]).
//!
//! AVL's `CMTOT` is in geometry axes (x aft, z up); the test turns it into
//! standard stability axes (x forward along the flight path, z down), where
//! a positive aileron (right trailing edge down) rolls left (`Cl < 0`) and
//! yaws right (`Cn > 0`): adverse yaw.
//!
//! The derivatives are AVL's control sensitivities (`Totals::derivs`),
//! which equal central differences at δ = ±0.5° exactly.
//!
//! Findings (16 chordwise vortices, 20 strips per half wing, lifting line
//! with 400 terms):
//! - `Cl_δa` is 11.4%, 10.5%, 9.1% below the lifting line at AR 6, 8, 12
//!   (the row's 15% holds). About 4 points of that is the chordwise
//!   discretisation of the hinge (T431: 3.9% short at 16 vortices); the
//!   rest is the lifting-surface gap of an antisymmetric load (as `Clp`,
//!   T415). Doubling the chordwise vortices raises `Cl_δa` by about 2%,
//!   doubling the strips moves it by under 1%. The lifting line itself
//!   converges slowly on the step (about 1% between 100 and 200 terms,
//!   0.2% between 400 and 800).
//! - `Cn_δa` is exactly zero at α = 0 (mirror symmetry) and adverse at
//!   α > 0. `Cn_δa/(CL Cl_δa)` stays constant within 0.7% from 1° to 8°
//!   (row: 5%), and is 12-16% smaller than the lifting line's, the gap
//!   closing with AR (0.84, 0.86, 0.88 of it at AR 6, 8, 12).

use std::path::Path;

use volar_aero::{OperatingPoint, Totals, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    flap_effectiveness, lifting_line_lift_slope, lifting_line_rolling_moment,
    lifting_line_yawing_moment,
};

const ARS: [f64; 3] = [6.0, 8.0, 12.0];
/// Inboard end of the aileron, as a fraction of the half span.
const ETA_A: f64 = 0.6;
const HINGE: f64 = 0.75;
const LL_TERMS: usize = 400;

/// Rectangular wing of span 2, aileron on the outer 40% of each half
/// span, `nc` chordwise vortices, `ns` cosine strips per half wing.
fn wing(ar: f64, nc: u32, ns: u32) -> String {
    let c = 2.0 / ar;
    let s = 4.0 / ar;
    let control = format!("CONTROL\naileron 1.0 {HINGE} 0.0 0.0 0.0 -1.0\n");
    format!(
        "T\n0.0\n0 0 0.0\n{s} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 {ns} 1.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 {ETA_A} 0.0 {c} 0.0\n{control}\
         SECTION\n0.0 1.0 0.0 {c} 0.0\n{control}",
        c / 4.0
    )
}

/// AVL's geometry-axis roll and yaw moments `(cm.x, cm.z)` turned into
/// standard stability axes at angle of attack `alpha`.
fn stability_axes(cm: Vec3, alpha: f64) -> (f64, f64) {
    let (roll, yaw) = (-cm.x, -cm.z);
    let (ca, sa) = (alpha.cos(), alpha.sin());
    (roll * ca + yaw * sa, yaw * ca - roll * sa)
}

fn solve_at(ar: f64, nc: u32, ns: u32, alpha: f64, deltas: &[f64]) -> Vec<Totals> {
    let f = parse_avl(&wing(ar, nc, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    deltas
        .iter()
        .map(|&d| {
            let op = OperatingPoint {
                alpha,
                beta: 0.0,
                wrot: Vec3::ZERO,
                delcon: vec![d],
                mach: 0.0,
                xyz_ref: f.header.xyz_ref,
                cdref: 0.0,
            };
            solve(&f, &mesh, &op, &[]).unwrap().totals
        })
        .collect()
}

/// `(CL, Cl_δa, Cn_δa)` at angle of attack `alpha` (radians), derivatives
/// per radian in standard stability axes, from AVL's control sensitivities
/// (per degree) at δ = 0.
fn lattice(ar: f64, nc: u32, ns: u32, alpha: f64) -> (f64, f64, f64) {
    let t = &solve_at(ar, nc, ns, alpha, &[0.0])[0];
    let (cld, cnd) = stability_axes(t.derivs.d[0].cm, alpha);
    let per_rad = 1f64.to_radians().recip();
    (t.loads.cl, cld * per_rad, cnd * per_rad)
}

/// Section angle change per radian of aileron: the thin-airfoil flap
/// effectiveness on the right aileron, the opposite on the left.
fn aileron_twist(eta: f64) -> f64 {
    let tau = -flap_effectiveness(HINGE);
    if eta > ETA_A {
        tau
    } else if eta < -ETA_A {
        -tau
    } else {
        0.0
    }
}

/// AVL's control sensitivities equal central differences at δ = ±0.5°
/// (the loads are quadratic in δ, T282), so the derivatives are AVL's.
#[test]
fn sensitivities_are_central_differences() {
    let alpha = 4f64.to_radians();
    let t = solve_at(8.0, 8, 10, alpha, &[0.0, 0.5, -0.5]);
    let d = stability_axes(t[0].derivs.d[0].cm, alpha);
    let p = stability_axes(t[1].loads.cm, alpha);
    let m = stability_axes(t[2].loads.cm, alpha);
    for (fd, an) in [(p.0 - m.0, d.0), (p.1 - m.1, d.1)] {
        assert!((fd - an).abs() < 1e-12 * an.abs(), "{fd} {an}");
    }
}

#[test]
fn roll_control_power_against_lifting_line() {
    let mut last_gap = f64::INFINITY;
    for ar in ARS {
        let ll = lifting_line_rolling_moment(|_| 1.0, ar, aileron_twist, LL_TERMS);
        let (_, cld, cnd) = lattice(ar, 16, 20, 0.0);
        assert!(cnd.abs() < 1e-12, "AR {ar}: Cn_da at alpha 0 {cnd}");
        assert!(ll < 0.0 && cld < 0.0, "AR {ar}: {cld} {ll}");
        let gap = 1.0 - cld / ll;
        assert!(gap > 0.0 && gap < 0.15, "AR {ar}: row's 15%: {gap}");
        assert!(gap < last_gap, "AR {ar}: the gap closes with AR");
        last_gap = gap;
    }
    // Lifting line on a step converges slowly but does converge.
    let ll400 = lifting_line_rolling_moment(|_| 1.0, 8.0, aileron_twist, 400);
    let ll800 = lifting_line_rolling_moment(|_| 1.0, 8.0, aileron_twist, 800);
    assert!((ll400 / ll800 - 1.0).abs() < 3e-3, "{ll400} {ll800}");
}

/// Slow in a debug build (1280 vortices): runs in the nightly slow set.
#[cfg(feature = "theory-slow")]
#[test]
fn roll_control_power_converges_with_the_mesh() {
    let (_, c16, _) = lattice(8.0, 16, 20, 0.0);
    let (_, c32, _) = lattice(8.0, 32, 20, 0.0);
    let (_, s40, _) = lattice(8.0, 16, 40, 0.0);
    // Finer chordwise mesh resolves the hinge better: more control power,
    // by about 2% (first order, T431).
    let dc = c32 / c16 - 1.0;
    assert!(dc > 0.01 && dc < 0.03, "chordwise: {dc}");
    let ds = s40 / c16 - 1.0;
    assert!(ds.abs() < 0.01, "spanwise: {ds}");
}

#[test]
fn adverse_yaw_is_proportional_to_lift() {
    let ar = 8.0;
    let mut ratios = Vec::new();
    for deg in [1.0f64, 2.0, 4.0, 8.0] {
        let (cl, cld, cnd) = lattice(ar, 16, 20, deg.to_radians());
        assert!(cl > 0.0 && cld < 0.0, "{deg} deg");
        assert!(cnd > 0.0, "{deg} deg: adverse yaw is nose right: {cnd}");
        ratios.push(cnd / (cl * cld));
    }
    let r0 = ratios[0];
    for r in &ratios {
        assert!((r / r0 - 1.0).abs() < 0.01, "Cn_da/(CL Cl_da): {ratios:?}");
    }
    // Against the lifting line, per unit CL and Cl_da of each model.
    let mut last = 0.0;
    for ar in ARS {
        let alpha = 4f64.to_radians();
        let (cl, cld, cnd) = lattice(ar, 16, 20, alpha);
        let ll_cl = lifting_line_lift_slope(|_| 1.0, ar, LL_TERMS) * alpha;
        let ll_cld = lifting_line_rolling_moment(|_| 1.0, ar, aileron_twist, LL_TERMS);
        let ll_cnd =
            lifting_line_yawing_moment(|_| 1.0, ar, |e| aileron_twist(e) + alpha, LL_TERMS);
        let ratio = (cnd / (cl * cld)) / (ll_cnd / (ll_cl * ll_cld));
        assert!((0.8..0.92).contains(&ratio), "AR {ar}: {ratio}");
        assert!(ratio > last, "AR {ar}: closer to the lifting line with AR");
        last = ratio;
    }
}
