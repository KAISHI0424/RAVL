//! T482: AVL's element-fraction flap at 2 to 16 chordwise vortices. The
//! T481 tunnel wing (equal chordwise spacing, `Cspace 0`) with a full-span
//! flap hinged at 0.7, 0.75 and 0.8 chord, against
//! [`element_fraction_flap_2d`] (lumped-vortex panels whose normals turn by
//! their chord fraction behind the hinge, as `amake.f` MAKESURF sets
//! `DCONTROL`) and thin-airfoil theory ([`flap_effectiveness`]).
//!
//! Findings (N image pairs 8/16/32, slopes from ±0.005°):
//! - The lattice's `cl_δ/cl_α` tends to the element-fraction model as
//!   `1/N²` (2-3e-4, 5-8e-5, 1.3-2e-5 at N 8, 16, 32); Richardson in
//!   `1/N²` puts it on the model within 7e-8. The model is exact for
//!   `nc` 2 at 0.45, 0.375, 0.3 (hinges 0.7, 0.75, 0.8).
//! - The model approaches thin-airfoil theory as `1/nc` (the hinge is a
//!   slope jump, as T462 found): `1 − eff/thin` is 10.1%, 5.1%, 2.4%
//!   (hinge 0.7), 10.2%, 5.4%, 2.8% (0.75) and 20.4%, 8.6%, 3.8% (0.8) at
//!   nc 4, 8, 16.
//! - A hinge on an element boundary (0.75 at nc 4, 8, 16) is not closer to
//!   thin-airfoil theory than one inside an element (0.7): the fractional
//!   elements already place the slope jump at the hinge in the mean.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{element_fraction_flap_2d, flap_effectiveness};

const HINGES: [f64; 3] = [0.7, 0.75, 0.8];

/// Wing [0, 1] plus `n` far-wall image pairs, flap hinged at `xh`.
fn tunnel(xh: f64, n: u32, nc: u32, cs: f64) -> String {
    let sec = |y: f64, m: u32| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\nflap 1.0 {xh} 0.0 0.0 0.0 1.0\n")
    };
    let mut s = format!(
        "T\n0.0\n1 0 0.0\n1.0 1.0 2.0\n0.25 0.0 0.0\nSURFACE\nTest\n{nc} {cs}\nCOMPONENT\n1\n{}{}",
        sec(0.0, 1),
        sec(1.0, 1)
    );
    if n > 0 {
        let m = 2 * n;
        s += &format!(
            "SURFACE\nImages\n{nc} {cs}\nCOMPONENT\n1\n{}{}",
            sec(1.0, m),
            sec(1.0 + 2.0 * f64::from(n), m)
        );
    }
    s
}

/// `(dcl/dδ, dcl/dα, dcm/dδ)` per radian from central differences at
/// ±`step` degrees.
fn slopes(xh: f64, n: u32, nc: u32, cs: f64, step: f64) -> (f64, f64, f64) {
    let f = parse_avl(&tunnel(xh, n, nc, cs)).unwrap();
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
fn lattice_tends_to_the_model_hinge_0_7() {
    lattice_tends_to_the_element_fraction_model(HINGES[0]);
}

#[test]
fn lattice_tends_to_the_model_hinge_0_75() {
    lattice_tends_to_the_element_fraction_model(HINGES[1]);
}

#[test]
fn lattice_tends_to_the_model_hinge_0_8() {
    lattice_tends_to_the_element_fraction_model(HINGES[2]);
}

/// The lattice against [`element_fraction_flap_2d`] at nc 2, 4, 8.
fn lattice_tends_to_the_element_fraction_model(xh: f64) {
    {
        for nc in [2u32, 4, 8] {
            let m = element_fraction_flap_2d(xh, nc as usize);
            let v: Vec<f64> = [8u32, 16, 32]
                .iter()
                .map(|&n| {
                    let (d, a, _) = slopes(xh, n, nc, 0.0, 0.005);
                    d / a / m - 1.0
                })
                .collect();
            let rich = (4.0 * v[2] - v[1]) / 3.0;
            println!(
                "hinge {xh} nc {nc}: model {m:.6}, lattice/model - 1 {v:?}, Richardson {rich:.1e}"
            );
            assert!(v[0] > 0.0 && v[0] < 4e-4, "{xh} {nc}: {v:?}");
            for w in v.windows(2) {
                let q = w[0] / w[1];
                assert!(q > 3.8 && q < 4.2, "{xh} {nc}: 1/N^2, {q}");
            }
            assert!(rich.abs() < 1e-6, "{xh} {nc}: {rich}");
        }
    }
}

#[test]
fn element_fraction_model_tends_to_thin_airfoil_theory() {
    // Exact for two elements: the first is untouched, the second turns by
    // its fraction 2 (1 - x_h) behind the hinge.
    for (xh, want) in [(0.7, 0.45), (0.75, 0.375), (0.8, 0.3)] {
        assert!((element_fraction_flap_2d(xh, 2) - want).abs() < 1e-12);
    }
    for xh in HINGES {
        let thin = -flap_effectiveness(xh);
        let gaps: Vec<f64> = [4, 8, 16, 32, 64]
            .iter()
            .map(|&nc| 1.0 - element_fraction_flap_2d(xh, nc) / thin)
            .collect();
        println!("hinge {xh}: 1 - model/thin at nc 4..64 {gaps:.4?}");
        assert!(
            gaps.windows(2).all(|w| w[1] > 0.0 && w[1] < w[0]),
            "{gaps:?}"
        );
        // First order from nc 8 on: each doubling halves the gap within 20%.
        for w in gaps[1..].windows(2) {
            let q = w[0] / w[1];
            assert!(q > 1.6 && q < 2.4, "{xh}: {q} {gaps:?}");
        }
    }
}
