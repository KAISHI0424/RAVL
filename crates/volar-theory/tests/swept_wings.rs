//! T425: untapered swept flat wings (span 2, sweep 0 to 45 degrees, AR 4
//! to 10): lift slope against Helmbold-Diederich
//! ([`helmbold_diederich_lift_slope`]) and the aerodynamic centre (`Xnp`)
//! as sweep grows.
//!
//! Findings (8 chordwise vortices, 20 to 80 strips per half wing):
//! - The lattice's lift slope is 5% to 7% below Helmbold-Diederich at every
//!   sweep; the unswept rectangular wing is already 6% to 7% below
//!   Helmbold (whose form suits elliptic-like loading; T149 found 0.84% at
//!   AR 20). Relative to the unswept wing, sweep lowers the slope as the
//!   formula says to within 3%.
//! - `Xnp` moves aft with sweep, but less than the mean chord does: as a
//!   fraction of the mean aerodynamic chord (leading edge at y = b/4) it
//!   falls from 0.238 c (AR 6, unswept) to about 0.17 c at 30 to 45
//!   degrees.
//! - The kink at the root of a swept wing makes the lattice converge only
//!   to first order in the strip width: each halving of the strips halves
//!   the change (AR 10: `Xnp` moves 2.1e-3 c, then 1.1e-3 c at 30
//!   degrees; 6.1e-3 c, then 3.0e-3 c at 45). The row's 0.2% convergence
//!   is not reached at 80 strips at 45 degrees; the first-order Richardson
//!   limit lies 0.1% to 0.3% of the chord beyond the 80-strip value.

use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, references, solve, stability_rates, stability_summary,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::helmbold_diederich_lift_slope;

const SWEEPS: [f64; 5] = [0.0, 15.0, 30.0, 35.0, 45.0];

/// Untapered wing of span 2 and aspect ratio `ar`, leading-edge (and
/// half-chord) sweep `deg` degrees, y-duplicated.
fn swept(ar: f64, deg: f64, ns: u32) -> String {
    let c = 2.0 / ar;
    let s = 2.0 * c;
    let xt = deg.to_radians().tan();
    format!(
        "S\n0.0\n0 0 0.0\n{s} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 {ns} -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n{xt} 1.0 0.0 {c} 0.0\n"
    )
}

/// `(CL_alpha, Xnp)` at α = 0.05, reference point at the root leading edge.
fn derivs(ar: f64, deg: f64, ns: u32) -> (f64, f64) {
    let f = parse_avl(&swept(ar, deg, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let alpha = 0.05;
    let op = OperatingPoint {
        alpha,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, alpha, -1.0);
    let refs = references(&f.header);
    let fd = force_derivatives(&s.totals, &vinfab(alpha, 0.0), &rates, refs);
    let x = stability_summary(&s.totals, &vinfab(alpha, 0.0), &rates, alpha, 0.0, refs)
        .neutral_point
        .unwrap();
    (fd.cl.alpha, x)
}

#[test]
fn lift_slope_against_helmbold_diederich() {
    for ar in [4.0, 6.0, 10.0] {
        let mut ratio0 = 0.0;
        let mut last = f64::INFINITY;
        for deg in SWEEPS {
            let (cla, _) = derivs(ar, deg, 20);
            assert!(cla < last, "sweep lowers the slope: AR {ar} {deg}");
            last = cla;
            let ratio = cla / helmbold_diederich_lift_slope(ar, deg.to_radians(), 1.0);
            assert!(
                (0.92..0.96).contains(&ratio),
                "AR {ar} sweep {deg}: {ratio}"
            );
            if deg == 0.0 {
                ratio0 = ratio;
            }
            let sweep_effect = ratio / ratio0;
            assert!(
                (sweep_effect - 1.0).abs() < 0.03,
                "AR {ar} sweep {deg}: {sweep_effect}"
            );
        }
    }
}

#[test]
fn aerodynamic_centre_moves_aft_with_sweep() {
    for ar in [4.0, 6.0, 10.0] {
        let c = 2.0 / ar;
        let mut last = f64::NEG_INFINITY;
        for deg in SWEEPS {
            let (_, x) = derivs(ar, deg, 20);
            assert!(x > last, "AR {ar} sweep {deg}: {x} after {last}");
            last = x;
            // As a fraction of the mean chord, from its leading edge.
            let mac = (x - deg.to_radians().tan() * 0.5) / c;
            assert!((0.15..0.25).contains(&mac), "AR {ar} sweep {deg}: {mac}");
            if deg >= 30.0 {
                assert!(mac < 0.19, "AR {ar} sweep {deg}: {mac}");
            }
        }
    }
}

#[test]
fn root_kink_gives_first_order_convergence() {
    let ar = 10.0;
    let c = 2.0 / ar;
    for deg in [30.0, 45.0] {
        let r: Vec<(f64, f64)> = [20, 40, 80].iter().map(|&n| derivs(ar, deg, n)).collect();
        let (dx1, dx2) = (r[1].1 - r[0].1, r[2].1 - r[1].1);
        let (dl1, dl2) = (r[1].0 - r[0].0, r[2].0 - r[1].0);
        assert!(
            (1.6..2.4).contains(&(dx1 / dx2)),
            "Xnp, sweep {deg}: {dx1} {dx2}"
        );
        assert!(
            (1.6..2.4).contains(&(dl1 / dl2)),
            "CLa, sweep {deg}: {dl1} {dl2}"
        );
        // Richardson (first order): the limit is the finest value plus its
        // last change, under 0.4% of the chord beyond 80 strips.
        let x_inf = r[2].1 + dx2;
        assert!(
            (x_inf - r[2].1).abs() / c < 0.004,
            "sweep {deg}: {}",
            (x_inf - r[2].1) / c
        );
        assert!(
            dx2.abs() / c > 1e-3,
            "sweep {deg}: not converged at 80 strips"
        );
    }
}
