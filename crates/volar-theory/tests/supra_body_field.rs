//! T2010: supra's fuselage field at the wing and tail bound legs against
//! slender-body theory, at α = 5° (as T2009 on bd).
//!
//! The gaps come from `volar_theory::body_field::gaps` (WV − VV split
//! into crossflow and axial parts against
//! `analytic::slender_body_velocity`, every body summed).
//!
//! Findings (largest body radius R = 1.095, 28 body nodes):
//! - Inner wing: within 1.7% beyond 4 R, 0.25% beyond 15 R; outer wing
//!   (all beyond 15 R): 0.24%; stab (all inside 15 R): 1.0%. Tighter
//!   than bd (5%, 12 nodes), as AVL's segment-wise constant strengths
//!   come closer to the smooth distribution with more body nodes.
//! - The fin lies in the plane of symmetry above the pod, inside 4 R,
//!   so it has no point to compare.

use volar_theory::body_field::gaps;

#[test]
fn supra_fuselage_is_slender_body_theory() {
    let (g, rmax) = gaps("supra");
    println!("supra largest body radius {rmax:.3}");
    for s in &g {
        println!(
            "supra {}: gap beyond 4 R {:.4} ({} points), beyond 15 R {:.4} ({} points)",
            s.name, s.near, s.n_near, s.far, s.n_far
        );
    }
    let get = |n: &str| g.iter().find(|s| s.name == n).unwrap();
    // Wings: inboard part within 2.5%, beyond 15 radii within 0.4%.
    let inner = get("Inner Wing");
    assert!(
        inner.near < 0.025 && inner.far < 0.004 && inner.n_far > 20,
        "{inner:?}"
    );
    let outer = get("Outer Wing");
    assert!(
        outer.near < 0.004 && outer.n_far == outer.n_near && outer.n_far > 100,
        "{outer:?}"
    );
    // Stab: all of it lies within 15 radii; within 1.5% beyond 4 radii.
    let stab = get("Stab");
    assert!(
        stab.near < 0.015 && stab.n_near > 20 && stab.n_far == 0,
        "{stab:?}"
    );
    // The fin stands in the plane of symmetry: no point beyond 4 radii.
    let fin = get("Fin");
    assert_eq!((fin.n_near, fin.n_far), (0, 0), "{fin:?}");
}
