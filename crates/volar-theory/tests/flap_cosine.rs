//! T483: AVL's element-fraction flap with cosine chordwise spacing. The
//! T482 tunnel wing at `Cspace 1` against
//! [`element_fraction_flap_at`] on AVL's cosine panel edges, vortices and
//! control points (`volar_geom::spacing::cspacer`), and against thin-airfoil
//! theory.
//!
//! Findings (N image pairs 8/16/32, slopes from ±0.005°):
//! - The lattice tends to the cosine model as `1/N²` (2.5-3.4e-4,
//!   6-9e-5, 1.6-2.2e-5); Richardson in `1/N²` within 8e-8 (the row's
//!   1e-6). For nc 2 the model gives 0.4342, 0.3618, 0.2894 (hinges 0.7,
//!   0.75, 0.8).
//! - Cosine spacing reaches thin-airfoil flap effectiveness more slowly
//!   than equal spacing, still as `1/nc`: `1 − eff/thin` at nc 8, 16, 32,
//!   64 is 6.8%, 3.4%, 1.7%, 0.84% (cosine) against 5.1%, 2.4%, 1.2%,
//!   0.58% (equal) for hinge 0.7, about 1.4 times larger: cosine spacing
//!   puts its panels at the leading and trailing edges, and the hinge's
//!   slope jump sits mid-chord where the panels are widest.

use std::path::Path;

use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_geom::spacing::cspacer;
use volar_io::avl::parse_avl;
use volar_theory::analytic::{
    element_fraction_flap_2d, element_fraction_flap_at, flap_effectiveness,
};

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

fn cosine_model(xh: f64, nc: usize) -> f64 {
    let c = cspacer(nc, 1.0, 1.0);
    element_fraction_flap_at(&c.edges, &c.vortex, &c.control, xh)
}

#[test]
fn lattice_tends_to_the_cosine_model_hinge_0_7() {
    lattice_tends_to_the_cosine_model(HINGES[0]);
}

#[test]
fn lattice_tends_to_the_cosine_model_hinge_0_75() {
    lattice_tends_to_the_cosine_model(HINGES[1]);
}

#[test]
fn lattice_tends_to_the_cosine_model_hinge_0_8() {
    lattice_tends_to_the_cosine_model(HINGES[2]);
}

/// The `Cspace 1` lattice against the cosine element-fraction model.
fn lattice_tends_to_the_cosine_model(xh: f64) {
    for nc in [2u32, 4, 8] {
        let m = cosine_model(xh, nc as usize);
        let v: Vec<f64> = [8u32, 16, 32]
            .iter()
            .map(|&n| {
                let (d, a, _) = slopes(xh, n, nc, 1.0, 0.005);
                d / a / m - 1.0
            })
            .collect();
        let rich = (4.0 * v[2] - v[1]) / 3.0;
        println!(
            "hinge {xh} nc {nc}: cosine model {m:.6}, lattice/model - 1 {v:?}, Richardson {rich:.1e}"
        );
        assert!(v[0] > 0.0 && v[0] < 4e-4, "{xh} {nc}: {v:?}");
        for w in v.windows(2) {
            let q = w[0] / w[1];
            assert!(q > 3.8 && q < 4.2, "{xh} {nc}: 1/N^2, {q}");
        }
        assert!(rich.abs() < 1e-6, "{xh} {nc}: {rich}");
    }
}

#[test]
fn cosine_spacing_converges_more_slowly_for_flaps() {
    for xh in HINGES {
        let thin = -flap_effectiveness(xh);
        let gaps: Vec<(f64, f64)> = [8usize, 16, 32, 64]
            .iter()
            .map(|&nc| {
                (
                    1.0 - element_fraction_flap_2d(xh, nc) / thin,
                    1.0 - cosine_model(xh, nc) / thin,
                )
            })
            .collect();
        println!("hinge {xh}: 1 - model/thin (equal, cosine) at nc 8..64 {gaps:.4?}");
        for &(u, c) in &gaps {
            assert!(c > u && c < 2.0 * u, "{xh}: {u} {c}");
        }
        for w in gaps.windows(2) {
            let q = w[0].1 / w[1].1;
            assert!(q > 1.6 && q < 2.4, "{xh}: cosine 1/nc, {q}");
        }
    }
}
