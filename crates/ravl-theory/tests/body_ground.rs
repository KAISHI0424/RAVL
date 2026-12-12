//! T2022: a body in ground effect. The sub sample's closed body
//! (diameter 0.5, length 5, Sref 0.25) alone, at α = 0.05, with a ground
//! plane (`iZsym = 1`) 1 to 5 diameters below its axis.
//!
//! Theory (Lagally's theorem; Milne-Thomson, *Theoretical
//! Hydrodynamics*, §9.22; Katz and Plotkin §3.3): the wall's image of the
//! body's source line induces a vertical velocity `w` at the body's own
//! sources, and a source of strength `m` in a stream `w` feels `−ρ m w`.
//! With `m = U ΔS` per segment the body is drawn toward the ground:
//! `CFz = −2 Σ ΔS w̃ / Sref` (`w̃ = w/U` from
//! [`analytic::source_line_velocity`] on the image axis). Close to the
//! wall the image acts like a 2D source line (`1/h²` per unit `ΔS²`
//! after the integration, roughly); far away like a point dipole pair.
//!
//! AVL's BDFORC uses only the free stream and the rotation at each body
//! segment (`VEFF = (VINF + VROT)`, `aero.f`), so a body's own force does
//! not see image planes, wings or other bodies.
//!
//! Findings:
//! - AVL's body force and moment are the same at every height as in
//!   free air (to 1e-14): no ground effect on a body, though the image
//!   body does change the flow at the surfaces.
//! - Theory draws sub's body toward the ground with CFz −0.0357 at one
//!   diameter, −0.0094 at two and −0.0008 at five, decaying as h^−1.9
//!   close in (1 to 2 D) and h^−2.9 further out (3 to 5 D). The closed
//!   body has no lift in free air, so this is the whole vertical force;
//!   for scale, its Munk moment at α 0.05 is Cm 0.055. Logged as AVL
//!   behaviour.

use ravl_aero::{OperatingPoint, solve};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_theory::analytic;
use ravl_theory::body_field::bodies_only;
use std::f64::consts::PI;

const ALPHA: f64 = 0.05;
const HEIGHTS: [f64; 5] = [1.0, 1.5, 2.0, 3.0, 5.0];

#[test]
fn closed_body_near_the_ground() {
    let (f0, mesh0) = bodies_only("sub");
    let dir = ravl_testdata::sample_path("sub.avl");
    let dir = dir.parent().unwrap();
    assert_eq!(mesh0.bodies.len(), 1);
    let b = &mesh0.bodies[0];
    let nodes = mesh0.body_nodes[b.first_node..b.first_node + b.n_nodes].to_vec();
    let d = 2.0 * nodes.iter().map(|n| n.radius).fold(0.0, f64::max);
    let za = nodes[nodes.len() / 2].point.z;
    // Body (Fz, Cm, CL) with the given z symmetry.
    let run = |izsym: i32, zsym: f64| {
        let mut f = f0.clone();
        f.header.izsym = izsym;
        f.header.zsym = zsym;
        let mesh = Mesh::from_avl(&f, dir, false).unwrap();
        let op = OperatingPoint {
            alpha: ALPHA,
            beta: 0.0,
            wrot: Vec3::ZERO,
            delcon: vec![0.0; mesh.n_controls],
            mach: 0.0,
            xyz_ref: f.header.xyz_ref,
            cdref: 0.0,
        };
        let s = solve(&f, &mesh, &op, &vec![0.0; mesh.n_designs]).unwrap();
        let body = &s.bodies[0];
        [
            body.cf.x, body.cf.y, body.cf.z, body.cm.x, body.cm.y, body.cm.z,
        ]
    };
    let free = run(0, 0.0);
    let scale = free.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    let sref = f0.header.sref_used();
    let mut theory = Vec::new();
    for hd in HEIGHTS {
        let zg = za - hd * d;
        let ground = run(1, zg);
        for (g, a) in ground.iter().zip(&free) {
            assert!((g - a).abs() <= 1e-14 * scale, "h/D {hd}: {g} vs {a}");
        }
        let image: Vec<[f64; 3]> = nodes
            .iter()
            .map(|n| [n.point.x, 2.0 * zg - n.point.z, n.radius])
            .collect();
        let cfz: f64 = nodes
            .windows(2)
            .map(|w| {
                let ds = PI * (w[1].radius.powi(2) - w[0].radius.powi(2));
                let p = [
                    0.5 * (w[0].point.x + w[1].point.x),
                    0.0,
                    0.5 * (w[0].point.z + w[1].point.z),
                ];
                -2.0 * ds * analytic::source_line_velocity(&image, p, 20_000)[2] / sref
            })
            .sum();
        println!(
            "h/D {hd}: AVL body Fz {:.6e}, Cm {:.6e} (as in free air); theory CFz {cfz:.4e}",
            ground[2], ground[4]
        );
        theory.push(cfz);
    }
    let slope = |i: usize, j: usize| (theory[i] / theory[j]).ln() / (HEIGHTS[j] / HEIGHTS[i]).ln();
    let (near, far) = (slope(0, 2), slope(3, 4));
    println!("decay exponent: 1-2 D {near:.3}, 3-5 D {far:.3}");
    assert!(theory.iter().all(|&c| c < 0.0), "attraction");
    assert!((-0.037..-0.034).contains(&theory[0]), "{}", theory[0]);
    assert!((1.8..2.1).contains(&near), "{near}");
    assert!((2.7..3.0).contains(&far), "{far}");
    // The closed body carries no lift in free air: the attraction is the
    // whole vertical force theory adds.
    assert!(free[2].abs() < 1e-3 * theory[0].abs(), "{}", free[2]);
}
