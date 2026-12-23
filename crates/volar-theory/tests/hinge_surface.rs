//! T2063: flap hinge moments under a free surface.
//!
//! T2059's 2D flap plate (chord 1, 8 equally spaced chordwise vortices,
//! a flap hinged at 0.7 chord; the plate's and the side-wall image
//! strips' flaps as separate controls deflected together) below AVL's
//! constant-pressure plane (`IZsym = −1`) at h/c 0.1, 0.25 and 1. Under
//! a surface the side-wall gap is about 0.5/N (T465), so every value is
//! extrapolated in 1/N from 16 and 32 image pairs. Cases: α = 0 and 3°
//! with the flap at 0 and ±2°.
//!
//! Theory: the moment about the hinge of the lumped forces of
//! `analytic::plate_flap_2d_loads` with a `+1` image at `z = h`.
//!
//! Findings:
//! - AVL equals the model within 3e-4 when extrapolated from 16 and 32
//!   pairs, and within 1e-4 from 32 and 64 (theory-slow); the α case
//!   closes slowest.
//! - The surface cuts both hinge moments, the α part more than the δ
//!   part, the mirror of the ground (T2059): `ch_δ` ×0.685 and the α
//!   secant (0 to 3°) ×0.599 of free air at h/c 0.1, ×0.816 and ×0.627 at
//!   0.25, ×0.965 and ×0.879 at 1 (ground at h/c 0.1: ×1.96 and ×2.87).

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_flap_2d_loads;

const NC: usize = 8;

/// AVL's hinge moment of the plate at `alpha` and flap `d` (degrees),
/// surface `hc` above, `pairs` image pairs; and the plate's gains.
fn run(hc: f64, pairs: u32, alpha: f64, d: f64) -> (f64, Vec<f64>) {
    let sec = |y: f64, m: u32, name: &str| {
        format!("SECTION\n0.0 {y} 0.0 1.0 0.0 {m} 0.0\nCONTROL\n{name} 1.0 0.7 0.0 0.0 0.0 1.0\n")
    };
    let surf = |surface: &str, y0: f64, y1: f64, m: u32, control: &str| {
        format!(
            "SURFACE\n{surface}\n{NC} 0.0\nCOMPONENT\n1\n{}{}",
            sec(y0, m, control),
            sec(y1, m, control)
        )
    };
    let text = format!(
        "S\n0.0\n1 -1 {hc}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        surf("Test", 0.0, 1.0, 1, "flap"),
        surf(
            "Images",
            1.0,
            1.0 + 2.0 * f64::from(pairs),
            2 * pairs,
            "flapi"
        )
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    let gains = mesh.vortices[..NC]
        .iter()
        .map(|v| v.control_gain[0])
        .collect();
    let op = OperatingPoint {
        alpha: alpha.to_radians(),
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d, d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    (solve(&f, &mesh, &op, &[]).unwrap().hinges[0].value, gains)
}

/// The model's hinge moment.
fn model(gains: &[f64], alpha: f64, d: f64, image: Option<(f64, f64)>) -> f64 {
    plate_flap_2d_loads(gains, d.to_radians(), alpha.to_radians(), image)
        .iter()
        .zip(gains)
        .map(|(&(x, _, fz), g)| -g * (x - 0.7) * fz)
        .sum()
}

/// (ch_δ at α = 0 from ±2°, ch_α secant from 0 to 3° at δ = 0).
fn slopes(f: &dyn Fn(f64, f64) -> f64) -> [f64; 2] {
    let (d, a) = (2f64.to_radians(), 3f64.to_radians());
    [(f(0.0, 2.0) - f(0.0, -2.0)) / (2.0 * d), f(3.0, 0.0) / a]
}

fn check(pairs: u32, tol: f64) {
    let (_, gains) = run(1.0, 16, 0.0, 0.0);
    let free = slopes(&|a, d| model(&gains, a, d, None));
    // (h/c, surface's ch_δ and ch_α over free air)
    let want = [
        (0.1, [0.685, 0.599]),
        (0.25, [0.816, 0.627]),
        (1.0, [0.965, 0.879]),
    ];
    for (hc, gain) in want {
        let img = Some((hc, 1.0));
        for (al, d) in [(0.0, 2.0), (0.0, -2.0), (3.0, 0.0)] {
            let (coarse, _) = run(hc, pairs, al, d);
            let (fine, _) = run(hc, 2 * pairs, al, d);
            let rich = 2.0 * fine - coarse;
            let m = model(&gains, al, d, img);
            println!(
                "h/c {hc} a {al} d {d} N {pairs}/{}: {coarse:.6} {fine:.6} R {rich:.6} \
                 model {m:.6}",
                2 * pairs
            );
            assert!(
                (rich / m - 1.0).abs() < tol,
                "h/c {hc} a {al} d {d}: {rich} {m}"
            );
        }
        let s = slopes(&|a, d| model(&gains, a, d, img));
        let g = [s[0] / free[0], s[1] / free[1]];
        println!("h/c {hc}: surface gains ch_d {:.3} ch_a {:.3}", g[0], g[1]);
        for (gi, wi) in g.iter().zip(gain) {
            assert!((gi - wi).abs() < 2e-3, "h/c {hc}: {g:?}");
        }
        assert!(g[1] < g[0] && g[0] < 1.0, "h/c {hc}: {g:?}");
    }
}

#[test]
fn hinge_moments_under_a_free_surface() {
    check(16, 3e-4);
}

#[cfg(feature = "theory-slow")]
#[test]
fn hinge_moments_under_a_free_surface_64_pairs() {
    check(32, 1e-4);
}
