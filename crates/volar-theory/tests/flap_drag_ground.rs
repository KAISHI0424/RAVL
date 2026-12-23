//! T2067: a flap's drag in 2D near the ground.
//!
//! T2055's 2D flap plate (chord 1, 8 equally spaced chordwise vortices,
//! a flap hinged at 0.7 chord; the plate's and the side images' flaps
//! as separate controls deflected together) over AVL's ground plane at
//! h/c 0.1, 0.25 and 1, at α = 0 with the flap at ±2° and 0.5°. AVL's
//! surface `cd` is its near-field drag: the x force of the bound legs'
//! local-velocity Kutta-Joukowski force.
//!
//! Theory: d'Alembert. A 2D lifting system in steady potential flow has
//! no drag, ground image or not: the x forces of
//! `analytic::plate_flap_2d_loads`, `−2 Γ_i w_i`, cancel (the image's
//! upwash on one vortex balances the downwash on another).
//!
//! Findings:
//! - The model's drag is zero to round-off (below 1e-18).
//! - AVL's is the leftover of the side walls' finite image span: below
//!   1e-5 of cl² with 16 image pairs at every height (2e-7 absolute at
//!   h/c 1, flap 2°), even in δ, and it falls as the pairs double, by
//!   about 8 (as 1/N³) at h/c 1.

use std::path::Path;
use volar_aero::{OperatingPoint, solve};
use volar_geom::Vec3;
use volar_geom::mesh::Mesh;
use volar_io::avl::parse_avl;
use volar_theory::analytic::plate_flap_2d_loads;

const NC: usize = 8;

/// AVL's (cd, cl) of the plate at flap `d` (degrees), ground `hc` below,
/// `pairs` image pairs, and the plate's control gains.
fn run(hc: f64, pairs: u32, d: f64) -> (f64, f64, Vec<f64>) {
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
        alpha: 0.0,
        beta: 0.0,
        wrot: Vec3::ZERO,
        delcon: vec![d, d],
        mach: 0.0,
        xyz_ref: f.header.xyz_ref,
        cdref: 0.0,
    };
    let s = solve(&f, &mesh, &op, &[]).unwrap();
    (s.surfaces[0].cd, s.surfaces[0].cl, gains)
}

#[test]
fn flap_drag_near_the_ground_is_dalembert() {
    for hc in [0.1, 0.25, 1.0] {
        let img = Some((-hc, -1.0));
        let mut even = Vec::new();
        for d in [2.0, -2.0, 0.5] {
            let (cd, cl, gains) = run(hc, 16, d);
            let model: f64 = plate_flap_2d_loads(&gains, f64::to_radians(d), 0.0, img)
                .iter()
                .map(|&(_, fx, _)| fx)
                .sum();
            println!(
                "h/c {hc} d {d}: AVL cd {cd:.3e} (cd/cl^2 {:.2e}), model {model:.3e}",
                cd / (cl * cl)
            );
            assert!(model.abs() < 1e-18, "h/c {hc} d {d}: model {model}");
            assert!(
                cd >= 0.0 && cd / (cl * cl) < 1e-5,
                "h/c {hc} d {d}: {cd} {cl}"
            );
            even.push(cd);
        }
        assert!((even[0] / even[1] - 1.0).abs() < 1e-6, "h/c {hc}: {even:?}");
    }
    let (c16, _, _) = run(1.0, 16, 2.0);
    let (c32, _, _) = run(1.0, 32, 2.0);
    println!(
        "h/c 1, flap 2: cd at 16 pairs {c16:.3e}, at 32 {c32:.3e}, ratio {:.2}",
        c16 / c32
    );
    assert!(c16 / c32 > 7.0 && c16 / c32 < 9.0, "{c16} {c32}");
}
