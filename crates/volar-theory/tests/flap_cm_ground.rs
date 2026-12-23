//! T2065: the pitching moment of a flap's lift near the ground.
//!
//! T2055's 2D flap plate (chord 1, 8 equally spaced chordwise vortices,
//! a flap hinged at 0.7 chord; the plate's and the side images' flaps
//! as separate controls deflected together, 16 image pairs) over AVL's
//! ground plane at h/c 0.1, 0.25 and 1, at α = 0 with the flap at ±2°.
//! The plate's `cm` about c/4 (surface `cm.y`, nose up positive) and cl
//! give the odd (linear) and even (δ²) parts, and each part's load centre
//! `x = 1/4 − cm/cl` in chords.
//!
//! Theory: the moment about c/4 of the lumped forces of
//! `analytic::plate_flap_2d_loads`, `−Σ (x_i − 1/4) f_z,i`.
//!
//! Findings:
//! - AVL's `cm` equals the model within 5e-5 at every height (cl within
//!   1e-4).
//! - The flap's linear load acts at 0.421 c at h/c 0.1, 0.417 c at 0.25
//!   and 0.413 c at 1: the ground moves it aft. The δ² load acts at
//!   0.412 to 0.413 c at every height, close to the linear centre, so the
//!   second-order flap lift adds about as much nose-down moment per unit
//!   lift as the flap's linear lift.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_flap_2d_loads;

const NC: usize = 8;

/// AVL's (cm, cl) of the plate at flap `d` (degrees), ground `hc` below,
/// and the plate's control gains.
fn run(hc: f64, d: f64) -> (f64, f64, Vec<f64>) {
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
    let gains = mesh.vortices[..NC]
        .iter()
        .map(|v| v.control_gain[0])
        .collect();
    let op = OperatingPoint {
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d, d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.surfaces[0].cm.y, s.surfaces[0].cl, gains)
}

/// Load centres (linear, δ²) in chords from (cm, cl) at ±2°.
fn centres(p: (f64, f64), m: (f64, f64)) -> (f64, f64) {
    (
        0.25 - (p.0 - m.0) / (p.1 - m.1),
        0.25 - (p.0 + m.0) / (p.1 + m.1),
    )
}

#[test]
fn flap_pitching_moment_near_the_ground() {
    let want = [
        (0.1, 0.4210, 0.4117),
        (0.25, 0.4166, 0.4126),
        (1.0, 0.4127, 0.4121),
    ];
    let mut last = f64::INFINITY;
    for (hc, lin, quad) in want {
        let img = Some((-hc, -1.0));
        let mut avl = Vec::new();
        let mut model = Vec::new();
        for d in [2.0, -2.0] {
            let (cm, cl, gains) = run(hc, d);
            let loads = plate_flap_2d_loads(&gains, f64::to_radians(d), 0.0, img);
            let mcm: f64 = loads.iter().map(|&(x, _, fz)| -(x - 0.25) * fz).sum();
            let mcl: f64 = loads.iter().map(|&(_, _, fz)| fz).sum();
            assert!((cm / mcm - 1.0).abs() < 5e-5, "h/c {hc} d {d}: {cm} {mcm}");
            assert!((cl / mcl - 1.0).abs() < 1e-4, "h/c {hc} d {d}: {cl} {mcl}");
            avl.push((cm, cl));
            model.push((mcm, mcl));
        }
        let (a_lin, a_quad) = centres(avl[0], avl[1]);
        let (m_lin, m_quad) = centres(model[0], model[1]);
        println!(
            "h/c {hc}: linear centre {a_lin:.4} c (model {m_lin:.4}), \
             delta^2 centre {a_quad:.4} c (model {m_quad:.4})"
        );
        assert!(
            (a_lin - lin).abs() < 5e-4 && (a_quad - quad).abs() < 5e-4,
            "h/c {hc}"
        );
        assert!(a_lin < last, "h/c {hc}: {a_lin} {last}");
        last = a_lin;
    }
}
