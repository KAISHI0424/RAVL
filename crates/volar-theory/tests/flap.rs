//! T431: a plain trailing-edge flap (AVL `CONTROL`, hinge at 70%, 75% and
//! 80% chord, gain 1) on a high-AR flat rectangular wing against
//! thin-airfoil flap theory: effectiveness `dα_L0/dδ`
//! ([`flap_effectiveness`]) and the quarter-chord moment per radian of
//! flap ([`thin_airfoil`] of the slope step).
//!
//! Derivatives by central differences at δ = ±0.5°, exact for AVL's loads,
//! which are quadratic in δ (T282).
//!
//! Findings (AR 200, 20 strips per half wing):
//! - The hinge is a slope jump, so the lattice converges only to first
//!   order in the chordwise spacing: the effectiveness is 3.3%, 3.9%, 4.8%
//!   short with 16 chordwise vortices and 1.6%, 1.9%, 2.3% with 32 (hinge
//!   0.7, 0.75, 0.8); the first-order Richardson limit is within 0.5% of
//!   theory. The row's 3% holds from 32 vortices.
//! - `Cm_δ` is within 3.2% at 16 and 1.1% at 32 vortices.

use std::path::Path;

use volar_aero::{OperatingPoint, force_derivatives, references, solve, stability_rates, vinfab};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{flap_effectiveness, thin_airfoil};

const AR: f64 = 200.0;
const HINGES: [f64; 3] = [0.7, 0.75, 0.8];

/// Rectangular wing of span 2, one full-span flap hinged at `xh`, `nc`
/// chordwise vortices (cosine), reference point at the quarter chord.
fn wing(xh: f64, nc: u32) -> String {
    let c = 2.0 / AR;
    let s = 4.0 / AR;
    let control = format!("CONTROL\nflap 1.0 {xh} 0.0 0.0 0.0 1.0\n");
    format!(
        "T\n0.0\n0 0 0.0\n{s} {c} 2.0\n{} 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 20 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\n{control}SECTION\n0.0 1.0 0.0 {c} 0.0\n{control}",
        c / 4.0
    )
}

/// `(dα_L0/dδ, dCm/dδ)` per radian of flap.
fn lattice(xh: f64, nc: u32) -> (f64, f64) {
    let f = parse_avl(&wing(xh, nc)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |d: f64| {
        let op = OperatingPoint {
            alpha: 0.0,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![d],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
        let fd = force_derivatives(&s.totals, &vinfab(0.0, 0.0), &rates, references(&f.header));
        (s.totals.loads.cl, fd.cl.alpha, s.totals.loads.cm.y)
    };
    let (clp, cla, cmp) = at(0.5);
    let (clm, _, cmm) = at(-0.5);
    let step = 1f64.to_radians();
    (-(clp - clm) / step / cla, (cmp - cmm) / step)
}

#[test]
fn flap_against_thin_airfoil_theory() {
    let mut last_gap = 0.0;
    for xh in HINGES {
        let eff = flap_effectiveness(xh);
        let (_, cm) = thin_airfoil(|x| if x > xh { -1.0 } else { 0.0 }, 200_000);
        let (e16, m16) = lattice(xh, 16);
        let (e32, m32) = lattice(xh, 32);
        let (g16, g32) = (1.0 - e16 / eff, 1.0 - e32 / eff);
        assert!(
            g16 > 0.0 && g32 > 0.0,
            "the lattice under-predicts: {g16} {g32}"
        );
        assert!(g32 < 0.025, "row's 3% at 32 vortices, hinge {xh}: {g32}");
        // First order in the chordwise spacing.
        assert!((1.6..2.6).contains(&(g16 / g32)), "hinge {xh}: {g16} {g32}");
        let limit = e32 + (e32 - e16);
        assert!(
            (limit / eff - 1.0).abs() < 5e-3,
            "hinge {xh}: {}",
            limit / eff
        );
        // The gap grows as the flap shortens (fewer vortices on it).
        assert!(g16 > last_gap, "hinge {xh}");
        last_gap = g16;
        assert!((m16 / cm - 1.0).abs() < 0.035, "hinge {xh}: {}", m16 / cm);
        assert!((m32 / cm - 1.0).abs() < 0.012, "hinge {xh}: {}", m32 / cm);
    }
}
