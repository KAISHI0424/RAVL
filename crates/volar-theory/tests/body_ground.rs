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
//! `analytic::source_line_velocity` on the image axis, in
//! `volar_theory::body_field::body_ground`). Close to the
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

use volar_theory::body_field::{GROUND_HEIGHTS, body_ground};

#[test]
fn closed_body_near_the_ground() {
    let g = body_ground("sub");
    let scale = g.free.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    for (k, hd) in GROUND_HEIGHTS.iter().enumerate() {
        for (a, b) in g.ground[k].iter().zip(&g.free) {
            assert!((a - b).abs() <= 1e-14 * scale, "h/D {hd}: {a} vs {b}");
        }
        println!(
            "h/D {hd}: AVL body Fz {:.6e}, Cm {:.6e} (as in free air); theory CFz {:.4e}",
            g.ground[k][2], g.ground[k][4], g.theory[k]
        );
    }
    let t = &g.theory;
    let slope =
        |i: usize, j: usize| (t[i] / t[j]).ln() / (GROUND_HEIGHTS[j] / GROUND_HEIGHTS[i]).ln();
    let (near, far) = (slope(0, 2), slope(3, 4));
    println!("decay exponent: 1-2 D {near:.3}, 3-5 D {far:.3}");
    assert!(t.iter().all(|&c| c < 0.0), "attraction");
    assert!((-0.037..-0.034).contains(&t[0]), "{}", t[0]);
    assert!((1.8..2.1).contains(&near), "{near}");
    assert!((2.7..3.0).contains(&far), "{far}");
    // The closed body carries no lift in free air: the attraction is the
    // whole vertical force theory adds.
    assert!(g.free[2].abs() < 1e-3 * t[0].abs(), "{}", g.free[2]);
}
