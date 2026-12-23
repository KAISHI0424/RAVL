//! T451: flap hinge moments against Glauert's thin-airfoil theory
//! ([`thin_airfoil_hinge_moments`]). A rectangular wing (chord 1) with a
//! full-span plain flap (AVL `CONTROL`, hinge at x/c = 0.6, 0.7, 0.8,
//! 0.85); AVL's `CHINGE` is the hinge moment over `q Sref Cref`, here the
//! 2D moment over `q c²`, with the opposite sign (an upward flap load
//! gives a negative `CHINGE`: the moment about +y of a lift aft of the
//! hinge).
//!
//! Findings:
//! - `Ch_α` takes the wing's 3D lift loss: at AR 20 (16 chordwise
//!   vortices) it is 0.79-0.84 of the 2D value, 0.91-0.97 once divided
//!   by `CL_α/2π`; at AR 200 (theory-slow, 50 chordwise vortices)
//!   0.980-0.982.
//! - `Ch_δ` hardly does: AR 20 0.95-1.05 of the 2D value; AR 200 1.004 to
//!   1.034 at the finest mesh. The flap's own camber load sits next to the
//!   hinge, where the downwash changes it little.
//! - `Ch_δ` converges slowly and not monotonically with the chordwise
//!   vortices (2-8% between 16 and 32 at AR 200): AVL switches whole
//!   vortices on or off at the hinge. AVL caps the chordwise count, so 64
//!   and 128 give the same mesh.
//! - The row's AR 20 within 10%: `Ch_δ` meets it, `Ch_α` does not (16-21%
//!   low, the 3D lift loss).

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::thin_airfoil_hinge_moments;

const HINGES: [f64; 4] = [0.6, 0.7, 0.8, 0.85];

/// Rectangular wing of chord 1 and aspect ratio `ar`, full-span flap at
/// `xh`, `nc` chordwise vortices (cosine), `ns` strips per half.
fn wing(ar: f64, xh: f64, nc: u32, ns: u32) -> String {
    let control = format!("CONTROL\nflap 1.0 {xh} 0.0 0.0 0.0 1.0\n");
    format!(
        "T\n0.0\n0 0 0.0\n{ar} 1.0 {ar}\n0.25 0.0 0.0\nSURFACE\nWing\n{nc} 1.0 {ns} -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\n{control}SECTION\n0.0 {} 0.0 1.0 0.0\n{control}",
        ar / 2.0
    )
}

/// `(CL_α, Ch_α, Ch_δ)` per radian, by central differences in α
/// (±0.02 rad) and AVL's own flap sensitivity.
fn lattice(ar: f64, xh: f64, nc: u32, ns: u32) -> (f64, f64, f64) {
    let f = parse_avl(&wing(ar, xh, nc, ns)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.totals.loads.cl, s.hinges[0].value, s.hinges[0].d[0])
    };
    let a = 0.02;
    let (clp, chp, chd) = at(a);
    let (clm, chm, _) = at(-a);
    // d[0] is per degree of flap.
    (
        (clp - clm) / (2.0 * a),
        (chp - chm) / (2.0 * a),
        chd * 180.0 / PI,
    )
}

#[test]
fn hinge_moments_against_glauert() {
    // (Ch_α/2D over CL_α/2π, Ch_δ/2D) at each hinge, measured at AR 20.
    let measured = [
        (0.9750, 0.9512),
        (0.9584, 0.9674),
        (0.9103, 0.9800),
        (0.9644, 1.0453),
    ];
    for (xh, (want_a, want_d)) in HINGES.into_iter().zip(measured) {
        let (ha, hd) = thin_airfoil_hinge_moments(xh, 200_000);
        let (cla, cha, chd) = lattice(20.0, xh, 16, 12);
        // Upward flap load: negative CHINGE.
        assert!(cha < 0.0 && chd < 0.0, "{xh}: {cha} {chd}");
        let ra = -cha / ha;
        let rd = -chd / hd;
        // Ch_α carries the 3D lift loss, Ch_δ hardly.
        assert!(ra > 0.78 && ra < 0.85, "{xh}: Ch_α {ra}");
        let lift_loss = cla / (2.0 * PI);
        assert!(
            (ra / lift_loss - want_a).abs() < 1e-3,
            "{xh}: {}",
            ra / lift_loss
        );
        assert!((rd - want_d).abs() < 1e-3, "{xh}: Ch_δ {rd}");
        assert!((rd - 1.0).abs() < 0.05, "{xh}: Ch_δ {rd}");
    }
}

/// Nearly 2D (AR 200): the 2D values within 3.5%, at AVL's largest
/// chordwise count (50; 64 gives the same mesh).
#[cfg(feature = "theory-slow")]
#[test]
fn hinge_moments_tend_to_glauert_in_2d() {
    for xh in HINGES {
        let (ha, hd) = thin_airfoil_hinge_moments(xh, 200_000);
        let (_, cha50, chd50) = lattice(200.0, xh, 50, 12);
        let (_, cha64, chd64) = lattice(200.0, xh, 64, 12);
        assert!(cha50 == cha64 && chd50 == chd64, "{xh}: KCMAX");
        let (ra, rd) = (-cha50 / ha, -chd50 / hd);
        assert!(ra > 0.975 && ra < 0.99, "{xh}: Ch_α {ra}");
        assert!(rd > 0.995 && rd < 1.04, "{xh}: Ch_δ {rd}");
    }
}
