//! T1861: docs/theory/horseshoe-vortex.md's formula blocks. The segment
//! and semi-infinite laws are the ones `volar_theory::analytic` writes out
//! (kernel.rs compares those with `vorvelc`); this test checks the page
//! states them, and checks the page's core law V_θ = Γ/(2π) · r /
//! sqrt(r⁴ + rcore⁴) on `vorvelc` itself: a trailing leg that starts far
//! upstream of the point acts as an infinite line, for core radii 0.01 to
//! 1 and distances 0.001 to 10, to 1e-8 relative (AVL's 1/(4π) constant is
//! 5.7e-9 off).

use volar_aero::vortex::vorvelc;
use volar_geom::Vec3;
use volar_testdata::doc_blocks;

const PAGE: &str = "docs/theory/horseshoe-vortex.md";

#[test]
fn the_page_states_the_segment_and_semi_infinite_laws() {
    let blocks = doc_blocks(PAGE, "text");
    let has = |s: &str| blocks.iter().any(|b| b.contains(s));
    assert!(has(
        "V = Γ / (4π) · (r1 × r2) / |r1 × r2|² · r0 · (r1/|r1| − r2/|r2|)"
    ));
    assert!(has("r0 = b − a,   r1 = p − a,   r2 = p − b"));
    assert!(has(
        "|V| = Γ / (4π h) · (1 + cos θ1),   h = |e × (p − a)|,   cos θ1 = e · (p − a) / |p − a|"
    ));
}

#[test]
fn vorvelc_follows_the_page_core_law_on_a_long_leg() {
    let core = doc_blocks(PAGE, "text")
        .into_iter()
        .find(|b| b.starts_with("V_θ"))
        .expect("the core block");
    assert_eq!(core.trim_end(), "V_θ = Γ / (2π) · r / sqrt(r⁴ + rcore⁴)");
    // Leg from a = (-1e7, 0, 0) to x = +infinity; the other leg starts at
    // b, 1e9 away in y, and adds about 1e-10 of the speed at most.
    let a = Vec3::new(-1e7, 0.0, 0.0);
    let b = Vec3::new(-1e7, 1e9, 0.0);
    let mut checked = 0;
    for rcore in [0.01, 0.1, 0.3, 1.0] {
        for r in [1e-3, 1e-2, 0.05, 0.1, 0.5, 1.0, 3.0, 10.0] {
            let p = Vec3::new(0.0, 0.0, r);
            let v = vorvelc(p, false, a, b, 1.0, rcore);
            let got = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
            let want = 1.0 / (2.0 * std::f64::consts::PI) * r / (r.powi(4) + rcore.powi(4)).sqrt();
            assert!(
                (got - want).abs() <= 1e-8 * want,
                "rcore {rcore}, r {r}: {got} vs {want}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 32);
    // Without a core the law is the bare 1/(2π r).
    let v = vorvelc(Vec3::new(0.0, 0.0, 0.2), false, a, b, 1.0, 0.0);
    let got = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    assert!(
        (got * 2.0 * std::f64::consts::PI * 0.2 - 1.0).abs() < 1e-8,
        "{got}"
    );
}
