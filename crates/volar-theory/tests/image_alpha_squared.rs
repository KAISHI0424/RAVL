//! T2038: AVL's lift near an image plane has a part in α², which is what
//! the α = 0.05 gaps of T2030, T2034 and T2036 measured.
//!
//! Flat rectangular half wings (y symmetry, span 2, AR 1 to 16, 8
//! chordwise vortices, 24 strips per side) at h/c = 0.1, 0.25 and 1 over
//! AVL's ground plane (`IZsym = 1`, plane below) and under a
//! constant-pressure plane (`IZsym = −1`, plane above), solved at
//! α = ±0.02: the odd part gives the lift slope `CL_α`, the even part
//! the second-order lift `CL_αα` (`CL ≈ CL_α α + CL_αα α²`).
//!
//! Theory:
//! - Linear part: the combined image model of T2030/T2034, the 2D plate
//!   (`analytic::ground_flat_plate_2d`, `free_surface_flat_plate_2d`) as
//!   the section slope of the image lifting line
//!   (`analytic::ground_lifting_line_loads`,
//!   `free_surface_lifting_line_loads`), over the free-air slope.
//! - Second-order part: AVL's Kutta-Joukowski force uses the local
//!   velocity, which the image vortices change in proportion to the
//!   circulation, so the lift gains a part in α² (T463 in 2D). The 2D
//!   plate's `cl_αα` (third value of the 2D functions) is for an image
//!   below the plate; with the plane above the plate (the hydrofoil
//!   under a surface) the image's streamwise velocity, and so `cl_αα`,
//!   changes sign.
//!
//! Findings:
//! - The linear part follows the combined model: within 0.5% from AR 8
//!   up at every height, 1.3% at AR 4. At AR 1 and 2 the model is high
//!   by 1.7% to 8.7% over the ground and low by 1.2% to 4.3% under the
//!   surface.
//! - The α² part is the 2D plate's: both planes slow the flow at the
//!   wing (an image below with the opposite circulation, or above with
//!   the same), so `CL_αα < 0` in both cases, and at AR 16
//!   `CL_αα / CL_α²` is within 8% of `cl_αα / cl_α²` of the plate (within
//!   2% from h/c = 0.25 down).
//! - At α = 0.05 on AR 8 at h/c = 0.25 this part is −4.8% of the lift
//!   over the ground and −2.0% under the surface: the gaps T2030, T2034
//!   and T2036 measured there. It reaches −13% over the ground at
//!   h/c = 0.1.

use std::f64::consts::PI;
use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    free_surface_flat_plate_2d, free_surface_lifting_line_loads, ground_flat_plate_2d,
    ground_lifting_line_loads,
};

const ARS: [f64; 5] = [1.0, 2.0, 4.0, 8.0, 16.0];
const HC: [f64; 3] = [0.1, 0.25, 1.0];
const ALPHA: f64 = 0.02;

/// `(CL_α, CL_αα)` of a flat rectangular half wing with the plane
/// `(iz, zsym)`.
fn slopes(ar: f64, iz: i32, zsym: f64) -> (f64, f64) {
    let c = 2.0 / ar;
    let text = format!(
        "W\n0.0\n1 {iz} {zsym}\n{} {c} 2.0\n0.0 0.0 0.0\nSURFACE\nWing\n8 1.0 24 -2.0\n\
         SECTION\n0.0 0.0 0.0 {c} 0.0\nSECTION\n0.0 1.0 0.0 {c} 0.0\n",
        2.0 * c
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    let cl = |alpha: f64| {
        let op = OperatingPoint {
            alpha,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        solve(&f, &mesh, &op, &[]).unwrap().totals.loads.cl
    };
    let (p, m) = (cl(ALPHA), cl(-ALPHA));
    ((p - m) / (2.0 * ALPHA), (p + m) / (2.0 * ALPHA * ALPHA))
}

#[test]
fn image_planes_add_an_alpha_squared_lift() {
    for &ar in &ARS {
        let (free, free2) = slopes(ar, 0, 0.0);
        assert!(free2.abs() < 1e-9 * free, "{free2}");
        let far = ground_lifting_line_loads(|_| 1.0, ar, 1e6, |_| 1.0, 400).0;
        for &hc in &HC {
            let h = hc * 2.0 / ar;
            for (name, iz, zsym) in [("ground", 1, -h), ("surface", -1, h)] {
                let (a, aa) = slopes(ar, iz, zsym);
                let (cla, _, claa) = if iz > 0 {
                    ground_flat_plate_2d(hc, 8)
                } else {
                    free_surface_flat_plate_2d(hc, 8)
                };
                let k = cla / (2.0 * PI);
                let ll = if iz > 0 {
                    ground_lifting_line_loads(|_| 1.0, ar / k, hc / ar, |_| 1.0, 400).0
                } else {
                    free_surface_lifting_line_loads(|_| 1.0, ar / k, hc / ar, |_| 1.0, 400).0
                };
                let gap = (a / free) / (k * ll / far) - 1.0;
                // The 2D plate's cl_αα is for the image below the plate.
                let claa = if iz > 0 { claa } else { -claa };
                let q = (aa / (a * a)) / (claa / (cla * cla));
                println!(
                    "AR {ar} h/c {hc} {name}: CL_a ratio {:.4}, linear gap {gap:.4}; \
                     CL_aa {aa:.3} (share at 0.05: {:.4}), vs 2D {q:.3}",
                    a / free,
                    aa * 0.05 / a
                );
                assert!(aa < 0.0, "{name}: {aa}");
                if ar >= 8.0 {
                    assert!(gap.abs() < 0.005, "{gap}");
                } else if ar >= 4.0 {
                    assert!(gap.abs() < 0.015, "{gap}");
                } else if iz > 0 {
                    assert!(gap < -0.015 && gap > -0.09, "{gap}");
                } else {
                    assert!(gap > 0.01 && gap < 0.045, "{gap}");
                }
                if ar >= 16.0 {
                    assert!((q - 1.0).abs() < 0.08, "{q}");
                }
            }
        }
    }
}
