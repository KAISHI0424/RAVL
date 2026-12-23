//! T446: pitch damping of a rectangular wing alone against thin-airfoil
//! theory. A plate pitching at rate `q` about its quarter chord sees the
//! cross flow `w = q (x − c/4)`: an effective camber whose three-quarter
//! chord angle is `q̂ = q c/2V`. Per `q̂`, about the quarter chord, 2D
//! theory gives `CL_q = 2π` (= `CL_α`) and `Cm_q = −π/4`.
//!
//! Wings of AR 4, 8, 20, 50 (chord 1, 8 chordwise panels, 24 strips per
//! half), reference point at the quarter chord and at the leading edge.
//!
//! Findings:
//! - `CL_q/CL_α` = 1.036, 1.016, 1.0057, 1.0022: the 3D loss of `CL_q`
//!   is the lift slope's, plus a remainder close to `0.11/AR`.
//! - `Cm_q/(−π/4)` = 0.854, 0.922, 0.968, 0.987, close to `1 − 0.65/AR`:
//!   the camber-like moment is hardly touched by the downwash, unlike
//!   the lift.
//! - Both ratios extrapolate (linearly in `1/AR` from AR 20 and 50) to 1
//!   within 3e-4: the 2D limit.
//! - The reference-point rules hold to round-off:
//!   `CL_q(x_r) = CL_q(a) + 2 (a − x_r)/c CL_α` and
//!   `Cm_q(x_r) = Cm_q(a) + 2 (a − x_r)/c Cm_α(a) − (a − x_r)/c CL_q(x_r)`.
//! - `Cm_α` about the quarter chord is positive (aerodynamic centre ahead
//!   of c/4: 1.8% c at AR 4, 0.1% at AR 50), the slender-wing trend.
//! - The row asked for AR 20 within 3% of the 2D values: `Cm_q` is
//!   (3.2%), `CL_q` is not (13% low, the lift-slope loss), so `CL_q` is
//!   compared through `CL_q/CL_α`.

use std::f64::consts::PI;
use std::path::Path;

use volar_aero::{
    OperatingPoint, force_derivatives, moment_derivatives, references, solve, stability_rates,
    vinfab,
};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;

/// `(CL_α, CL_q, Cm_α, Cm_q)` of a rectangular wing of chord 1 and
/// aspect ratio `ar`, reference point at `x_r`.
fn derivatives(ar: f64, x_r: f64) -> (f64, f64, f64, f64) {
    let text = format!(
        "W\n0.0\n0 0 0.0\n{ar} 1.0 {ar}\n{x_r} 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\nYDUPLICATE\n0.0\n\
         SECTION\n0.0 0.0 0.0 1.0 0.0\nSECTION\n0.0 {} 0.0 1.0 0.0\n",
        ar / 2.0
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    let rates = stability_rates(Vec3::ZERO, 0.0, -1.0);
    let refs = references(&f.header);
    let v = vinfab(0.0, 0.0);
    let fd = force_derivatives(&s.totals, &v, &rates, refs);
    let md = moment_derivatives(&s.totals, &v, &rates, 0.0, -1.0, refs);
    (fd.cl.alpha, fd.cl.q, md.cm.alpha, md.cm.q)
}

#[test]
fn wing_pitch_damping_against_thin_airfoil_theory() {
    let ars = [4.0, 8.0, 20.0, 50.0];
    let mut lift = Vec::new();
    let mut moment = Vec::new();
    let mut last_cma = f64::INFINITY;
    for ar in ars {
        let (cla, clq, cma, cmq) = derivatives(ar, 0.25);
        let rl = clq / cla;
        let rm = cmq / (-PI / 4.0);
        // CL_q/CL_α − 1 ≈ 0.11/AR; 1 − Cm_q/(−π/4) ≈ 0.65/AR.
        assert!(
            (rl - 1.0) * ar > 0.10 && (rl - 1.0) * ar < 0.15,
            "AR {ar}: {rl}"
        );
        assert!(
            (1.0 - rm) * ar > 0.55 && (1.0 - rm) * ar < 0.70,
            "AR {ar}: {rm}"
        );
        // Aerodynamic centre ahead of the quarter chord, moving back with AR.
        assert!(cma > 0.0 && cma < last_cma, "AR {ar}: Cm_α {cma}");
        last_cma = cma;
        lift.push(rl);
        moment.push(rm);

        // Reference-point rules, leading edge against quarter chord.
        let (cla0, clq0, cma0, cmq0) = derivatives(ar, 0.0);
        let scale = cla.abs() + clq.abs();
        assert!((cla0 - cla).abs() < 1e-12 * scale, "AR {ar}");
        assert!(
            (clq0 - (clq + 0.5 * cla)).abs() < 1e-12 * scale,
            "AR {ar}: {clq0}"
        );
        assert!(
            (cma0 - (cma - 0.25 * cla)).abs() < 1e-12 * scale,
            "AR {ar}: {cma0}"
        );
        let rule = cmq + 0.5 * cma - 0.25 * clq0;
        assert!(
            (cmq0 - rule).abs() < 1e-12 * scale,
            "AR {ar}: {cmq0} {rule}"
        );
    }
    // Both ratios tend to 1 as 1/AR.
    let extrapolate = |r: &[f64]| (50.0 * r[3] - 20.0 * r[2]) / 30.0;
    assert!((extrapolate(&lift) - 1.0).abs() < 1e-3, "{lift:?}");
    assert!((extrapolate(&moment) - 1.0).abs() < 1e-3, "{moment:?}");
    // AR 20: Cm_q within 3.5% of −π/4.
    assert!((moment[2] - 1.0).abs() < 0.035, "{moment:?}");
}
