//! T2059: flap hinge moments near the ground.
//!
//! T2055's 2D plate (chord 1, 8 equally spaced chordwise vortices, a
//! flap hinged at 0.7 chord) over AVL's ground plane at h/c 0.1, 0.25
//! and 1. The real wing's flap (`flap`) and the side-wall image strips'
//! flap (`flapi`) are separate control variables deflected together, so
//! AVL's hinge moment of the first (`CHINGE`, gain-weighted moment of
//! the bound-leg forces about the hinge, per `Sref Cref`) is the plate's
//! own. Cases: α = 0 and 3° with the flap at 0 and ±2°.
//!
//! Theory: the moment about the hinge of the lumped forces of
//! `analytic::plate_flap_2d_loads` (new: the per-vortex body-axis forces
//! of T2055's model), `−Σ g_i (x_i − 0.7) f_z,i`.
//!
//! Findings:
//! - AVL's hinge moment equals the model within 5e-5 (relative) at every
//!   height with 16 side pairs (1e-5 at h/c 0.1 and 0.25).
//! - The ground loads the flap more with α than with δ: at h/c 0.1 the
//!   hinge moment's α secant (0 to 3°) is ×2.87 of free air (model)
//!   against the lift's ×2.16, while `ch_δ` is ×1.96 against `cl_δ`'s
//!   ×2.14 (h/c 0.25: ×1.78, ×1.43, ×1.32, ×1.37). The second-order parts
//!   make the hinge moment at δ = −2° 7.5% larger than at +2° at
//!   h/c 0.1, 3.6% at 0.25 and 1.1% at 1.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_flap_2d_loads;

const NC: usize = 8;

/// AVL's hinge moment and cl of the plate at `alpha` and flap `d`
/// (degrees), ground `hc` below, and the plate's control gains.
fn run(hc: f64, alpha: f64, d: f64) -> (f64, f64, Vec<f64>) {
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
        "G\n0.0\n1 1 {}\n1.0 1.0 2.0\n0.25 0.0 0.0\n{}{}",
        -hc,
        surf("Test", 0.0, 1.0, 1, "flap"),
        surf("Images", 1.0, 33.0, 32, "flapi")
    );
    let f = parse_avl(&text).unwrap();
    let mesh = Mesh::from_avl(&f, Path::new("."), false).unwrap();
    assert_eq!(f.surfaces[0].name, "Test");
    assert_eq!(mesh.n_controls, 2);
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
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.hinges[0].value, s.surfaces[0].cl, gains)
}

/// (hinge moment, cl) of the model.
fn model(gains: &[f64], alpha: f64, d: f64, image: Option<(f64, f64)>) -> (f64, f64) {
    let (ca, sa) = (alpha.to_radians().cos(), alpha.to_radians().sin());
    let loads = plate_flap_2d_loads(gains, d.to_radians(), alpha.to_radians(), image);
    let hm = loads
        .iter()
        .zip(gains)
        .map(|(&(x, _, fz), g)| -g * (x - 0.7) * fz)
        .sum();
    let cl = loads.iter().map(|&(_, fx, fz)| fz * ca - fx * sa).sum();
    (hm, cl)
}

/// (ch_δ, ch_α, cl_δ, cl_α) per radian: δ from ±2° at α = 0, α as the
/// secant from 0 to 3° at δ = 0 (it carries the α² part).
fn slopes(f: &dyn Fn(f64, f64) -> (f64, f64)) -> [f64; 4] {
    let (d, a) = (2f64.to_radians(), 3f64.to_radians());
    let (p, m, q) = (f(0.0, 2.0), f(0.0, -2.0), f(3.0, 0.0));
    [
        (p.0 - m.0) / (2.0 * d),
        q.0 / a,
        (p.1 - m.1) / (2.0 * d),
        q.1 / a,
    ]
}

#[test]
fn hinge_moments_near_the_ground() {
    let (_, _, gains) = run(1.0, 0.0, 0.0);
    let free = slopes(&|a, d| model(&gains, a, d, None));
    // (h/c, gains of ch_δ, ch_α, cl_δ, cl_α over free air, ch(−2°)/ch(+2°))
    let want = [
        (0.1, [1.956, 2.870, 2.143, 2.155], 1.075),
        (0.25, [1.320, 1.776, 1.368, 1.433], 1.036),
        (1.0, [1.038, 1.109, 1.039, 1.043], 1.011),
    ];
    for (hc, gain, asym) in want {
        let img = Some((-hc, -1.0));
        for (al, d) in [(0.0, 2.0), (0.0, -2.0), (3.0, 2.0), (3.0, 0.0)] {
            let (h, cl, _) = run(hc, al, d);
            let (mh, mcl) = model(&gains, al, d, img);
            assert!(
                (h / mh - 1.0).abs() < 5e-5,
                "h/c {hc} a {al} d {d}: {h} {mh}"
            );
            assert!(
                (cl / mcl - 1.0).abs() < 1e-4,
                "h/c {hc} a {al} d {d}: {cl} {mcl}"
            );
        }
        let s = slopes(&|a, d| model(&gains, a, d, img));
        let g: Vec<f64> = s.iter().zip(&free).map(|(x, f)| x / f).collect();
        let r = model(&gains, 0.0, -2.0, img).0 / model(&gains, 0.0, 2.0, img).0;
        println!(
            "h/c {hc}: ch_d {:.5} ch_a {:.5} cl_d {:.4} cl_a {:.4}; gains {:.3} {:.3} {:.3} {:.3}; \
             ch(-2)/ch(+2) {:.4}",
            s[0], s[1], s[2], s[3], g[0], g[1], g[2], g[3], -r
        );
        for (gi, wi) in g.iter().zip(gain) {
            assert!((gi - wi).abs() < 2e-3, "h/c {hc}: gains {g:?}");
        }
        assert!((-r - asym).abs() < 2e-3, "h/c {hc}: {r}");
    }
    println!(
        "free air: ch_d {:.5} ch_a {:.5} cl_d {:.4} cl_a {:.4}",
        free[0], free[1], free[2], free[3]
    );
}
