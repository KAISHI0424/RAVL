//! T2042: AVL's reported lift slope near the ground at the operating α.
//!
//! The flat rectangular AR 8 half wing of T2040 (span 2, 8 chordwise
//! vortices, 24 strips per side) at h/c = 0.25 over AVL's ground plane
//! and in free air, at α = 0 to 0.12. AVL's `CL_α` is rebuilt from its
//! unit-freestream sensitivities as DERMATS does at β = 0 and zero rates
//! (`CL_α = −sin α CL_u + cos α CL_w + CL_a`, `Totals.derivs.u`,
//! `Totals.loads.cl_a`) and compared with the central difference of CL
//! in α (step 1e-5) and with the quadratic's slope `CL_α0 + 2 CL_αα α`
//! (`CL_αα` from α = ±0.005, as T2040).
//!
//! Findings:
//! - AVL's sensitivities include the second-order force: its reported
//!   `CL_α` equals the central difference to 1e-10 at every α, over the
//!   ground as in free air.
//! - Near the ground that slope falls with α: by 10% at α = 0.05 and 23%
//!   at α = 0.12 at h/c = 0.25, against 0.3% and 1.5% in free air. It
//!   follows `CL_α0 + 2 CL_αα α` within 0.7%; the rest is a cubic term.
//! - So AVL's stability derivatives near the ground belong to the α they
//!   were computed at; a derivative taken at small α overstates the lift
//!   slope at a trimmed α of 0.1 by 24%.

use std::path::Path;
use volar_aero::{OperatingPoint, Totals, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

const AR: f64 = 8.0;
const ALPHAS: [f64; 5] = [0.0, 0.02, 0.05, 0.1, 0.12];

/// A solver for the wing with the plane `(iz, zsym)`.
fn wing(iz: i32, zsym: f64) -> impl Fn(f64) -> Totals {
    let c = 2.0 / AR;
    let text = format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c,
        0.25 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    move |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap().totals
    }
}

/// DERMATS's `CL_α` at β = 0 and zero rates.
fn reported(t: &Totals, alpha: f64) -> f64 {
    let u = &t.derivs.u;
    -alpha.sin() * u[0].cl + alpha.cos() * u[2].cl + t.loads.cl_a
}

#[test]
fn ground_lift_slope_depends_on_alpha() {
    let c = 2.0 / AR;
    let ground = wing(1, -0.25 * c);
    let free = wing(0, 0.0);
    let e = 1e-5;
    let fd =
        |w: &dyn Fn(f64) -> Totals, a: f64| (w(a + e).loads.cl - w(a - e).loads.cl) / (2.0 * e);
    let q = 0.005;
    let (p, m) = (ground(q).loads.cl, ground(-q).loads.cl);
    let (a0, a2) = ((p - m) / (2.0 * q), (p + m) / (2.0 * q * q));
    let (g0, f0) = (reported(&ground(0.0), 0.0), reported(&free(0.0), 0.0));
    for al in ALPHAS {
        let (tg, tf) = (ground(al), free(al));
        let (rg, rf) = (reported(&tg, al), reported(&tf, al));
        let (dg, df) = (fd(&ground, al), fd(&free, al));
        let quad = a0 + 2.0 * a2 * al;
        println!(
            "alpha {al}: ground reported {rg:.6} (fd {dg:.6}, quadratic {quad:.6}, drop {:.4}); \
             free reported {rf:.6} (fd {df:.6}, drop {:.4})",
            1.0 - rg / g0,
            1.0 - rf / f0
        );
        assert!((rg / dg - 1.0).abs() < 1e-9 && (rf / df - 1.0).abs() < 1e-9);
        assert!((rg / quad - 1.0).abs() < 0.008, "{rg} {quad}");
        if al == 0.05 {
            assert!((1.0 - rg / g0 - 0.10).abs() < 0.01 && 1.0 - rf / f0 < 0.003);
        }
        if al == 0.12 {
            assert!((1.0 - rg / g0 - 0.23).abs() < 0.01 && 1.0 - rf / f0 < 0.02);
        }
        if al == 0.1 {
            assert!((g0 / rg - 1.24).abs() < 0.01, "{}", g0 / rg);
        }
    }
}
