//! T481: one chordwise vortex with a plain flap. The T462 tunnel wing
//! (chord 1, from AVL's `IYsym = 1` plane to a side wall at y = 1, the far
//! wall's N image pairs as one more surface to y = 1 + 2N, a full-span
//! `CONTROL` hinged at 0.6, 0.7, 0.8 chord) at `Nchord 1`.
//!
//! Findings:
//! - AVL does not look at where the control point sits: `MAKESURF`
//!   (`amake.f` lines 541 to 549) scales each element's deflection by the
//!   part of the element's chord behind the hinge, `FRACTE − FRACLE`. With
//!   one element over the whole chord that is `1 − x_h`, so the flap acts
//!   as a rotation of the whole plate by `(1 − x_h) δ`: `cl_δ/cl_α` is
//!   0.4, 0.3, 0.2 within 7e-10 for every N (the row expected 1 ahead of the
//!   3c/4 control point and 0 behind it; that is not how AVL works).
//! - Thin-airfoil theory gives 0.748, 0.661, 0.550: one chordwise vortex
//!   gets 46% to 64% too little flap effectiveness, and no quarter-chord
//!   moment from the flap (`cm_δ` zero to 1e-15, where thin-airfoil theory
//!   gives `−sin θ_f (1 − cos θ_f)/2`).
//! - `cl_δ` is exactly linear in δ (equal to 1e-12 for steps 0.5° and
//!   0.005°) while `cl_α` carries the force's local-velocity term (1.7e-5
//!   at 0.5°): AVL rotates only the normals for a control.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::flap_effectiveness;

const HINGES: [f64; 3] = [0.6, 0.7, 0.8];

/// Wing [0, 1] plus `n` far-wall image pairs, flap hinged at `xh`.
fn tunnel(xh: f64, n: u32, nc: u32) -> String {
    let sec = |y: f64, m: u32| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\nflap 1.0 {xh} 0.0 0.0 0.0 1.0\n")
    };
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
        sec(0.0, 1),
        sec(1.0, 1)
    );
    if n > 0 {
        let m = 2 * n;
        s += &format!(
            "SURFACE\nImages\n{nc} 1.0\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(1.0 + 2.0 * f64::from(n), m)
        );
    }
    s
}

/// `(dcl/dδ, dcl/dα, dcm/dδ)` per radian from central differences at
/// ±`step` degrees.
fn slopes(xh: f64, n: u32, step: f64) -> (f64, f64, f64) {
    let f = parse_avl(&tunnel(xh, n, 1)).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let at = |alpha: f64, d: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![d],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &[]).unwrap();
        (s.surfaces[0].cl, s.surfaces[0].cm.y)
    };
    let h = step.to_radians();
    let (dp, dm) = (at(0.0, step), at(0.0, -step));
    let (ap, am) = (at(h, 0.0), at(-h, 0.0));
    (
        (dp.0 - dm.0) / (2.0 * h),
        (ap.0 - am.0) / (2.0 * h),
        (dp.1 - dm.1) / (2.0 * h),
    )
}

#[test]
fn one_element_flap_rotates_the_plate_by_the_chord_fraction() {
    for xh in HINGES {
        let thin = -flap_effectiveness(xh);
        for n in [4u32, 16] {
            let (d, a, m) = slopes(xh, n, 0.005);
            let (d_big, _, _) = slopes(xh, n, 0.5);
            let eff = d / a;
            println!(
                "hinge {xh} N {n}: cl_d/cl_a {eff:.10} (1 - x_h {:.2}), thin airfoil {thin:.4}",
                1.0 - xh
            );
            assert!((eff - (1.0 - xh)).abs() < 3e-9, "{xh} {n}: {eff}");
            assert!((d_big / d - 1.0).abs() < 1e-12, "{xh} {n}: linear in delta");
            assert!(m.abs() < 1e-14, "{xh} {n}: cm_d {m}");
            assert!(thin > eff + 0.3, "{xh}: {thin}");
        }
    }
}
