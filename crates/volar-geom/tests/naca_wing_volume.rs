//! T665: analytic volume checks of the wing loft on NACA 0012 wings.
//!
//! AVL builds a `NACA` section from 50 stations evenly spaced in x
//! (`ainput.f`: `NASEC = MIN(50, IBX)`) with its own thickness polynomial
//! (closed trailing edge coefficient 0.1015). So:
//!
//! - At the shape's own stations, a rectangular untwisted wing's volume is
//!   the section polygon's area times the span, where that area is the
//!   trapezoid sum of AVL's thickness at x = i/49, computed here from the
//!   formula alone (to 1e-12), and a tapered wing's is that area times
//!   b (c_r^2 + c_r c_t + c_t^2) / 3 (its sections are similar, so every
//!   side quad is planar and the triangulated loft is the exact solid).
//! - That polygon is 0.268 % short of the analytic NACA 0012 area,
//!   0.0821... c^2 (10 t times the polynomial's exact integral): the
//!   50 even stations cut off the round leading edge, as AVL's own
//!   geometry does.
//! - Resampled to N cosine stations (`volar stl --chord-points`), the
//!   volume converges at second order to the 50-station value.

use volar_geom::loft::{wing_mesh, wing_mesh_with};
use volar_io::avl::{Surface, parse_avl};

/// AVL's NACA thickness (`THK`, the full thickness) at chord fraction x.
fn thk(x: f64, t: f64) -> f64 {
    (0.29690 * x.sqrt() - 0.12600 * x - 0.35160 * x.powi(2) + 0.28430 * x.powi(3)
        - 0.10150 * x.powi(4))
        * t
        * 10.0
}

/// The section polygon's area at AVL's 50 even stations, per unit chord^2.
fn polygon_area(t: f64) -> f64 {
    let x: Vec<f64> = (0..50).map(|i| f64::from(i) / 49.0).collect();
    x.windows(2)
        .map(|w| (w[1] - w[0]) * 0.5 * (thk(w[0], t) + thk(w[1], t)))
        .sum()
}

/// The analytic area of a NACA 00tt section per unit chord^2: 10 t times
/// the polynomial's integral over 0..1.
fn analytic_area(t: f64) -> f64 {
    10.0 * t * (0.29690 * 2.0 / 3.0 - 0.12600 / 2.0 - 0.35160 / 3.0 + 0.28430 / 4.0 - 0.10150 / 5.0)
}

/// A one-surface file: NACA `0012` sections of chord `root` at y = 0 and
/// `tip` at y = `span`, leading edges at x = 0 and `sweep`.
fn wing(root: f64, tip: f64, span: f64, sweep: f64) -> Surface {
    let text = format!(
        "Analytic wing\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\n\
         SURFACE\nWing\n8 1.0 12 1.0\n\
         SECTION\n0.0 0.0 0.0 {root} 0.0\nNACA\n0012\n\
         SECTION\n{sweep} {span} 0.0 {tip} 0.0\nNACA\n0012\n"
    );
    parse_avl(&text).unwrap().surfaces.remove(0)
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

#[test]
fn rectangular_wing_is_polygon_area_times_span() {
    let a50 = polygon_area(0.12);
    for (chord, span) in [(1.0, 1.0), (1.0, 5.0), (0.25, 3.0), (2.5, 0.75)] {
        let m = wing_mesh(&wing(chord, chord, span, 0.0), std::path::Path::new("")).unwrap();
        let want = a50 * chord * chord * span;
        assert!(
            rel(m.volume(), want) < 1e-12,
            "chord {chord} span {span}: {} vs {want}",
            m.volume()
        );
    }
}

#[test]
fn tapered_swept_wing_volume() {
    let a50 = polygon_area(0.12);
    for (root, tip, span, sweep) in [
        (1.0, 0.5, 4.0, 0.0),
        (2.0, 0.6, 6.0, 1.5),
        (0.8, 0.8, 2.0, 0.4),
        (1.0, 0.1, 3.0, -0.3),
    ] {
        let m = wing_mesh(&wing(root, tip, span, sweep), std::path::Path::new("")).unwrap();
        let want = a50 * span * (root * root + root * tip + tip * tip) / 3.0;
        assert!(
            rel(m.volume(), want) < 1e-12,
            "{root} {tip} {span} {sweep}: {} vs {want}",
            m.volume()
        );
    }
}

/// AVL's 50 even stations lose 0.268 % of the analytic NACA 0012 area.
#[test]
fn avl_polygon_against_the_analytic_section() {
    let exact = analytic_area(0.12);
    assert!(rel(exact, 0.08221) < 1e-12, "{exact}");
    let deficit = 1.0 - polygon_area(0.12) / exact;
    assert!((deficit - 0.002_681_257_8).abs() < 1e-9, "{deficit}");
    // More even stations close the gap (here, not in AVL): the
    // trapezoid error of sqrt(x) falls like h^1.5.
    let even = |n: i32| -> f64 {
        let x: Vec<f64> = (0..n).map(|i| f64::from(i) / f64::from(n - 1)).collect();
        x.windows(2)
            .map(|w| (w[1] - w[0]) * 0.5 * (thk(w[0], 0.12) + thk(w[1], 0.12)))
            .sum()
    };
    let (e1, e2) = (exact - even(1001), exact - even(4001));
    let ratio = e1 / e2;
    assert!((7.0..9.0).contains(&ratio), "{ratio}");
}

#[test]
fn chord_points_converge_at_second_order() {
    let s = wing(1.0, 1.0, 2.0, 0.0);
    let want = polygon_area(0.12) * 2.0;
    let err = |n: usize| {
        let m = wing_mesh_with(&s, std::path::Path::new(""), n).unwrap();
        // Linear interpolation in the 50-station polygon inscribes it.
        assert!(m.volume() <= want * (1.0 + 1e-12), "{n}");
        (want - m.volume()) / want
    };
    let errors: Vec<f64> = [25, 50, 100, 200, 400].iter().map(|&n| err(n)).collect();
    for w in errors.windows(2) {
        let ratio = w[0] / w[1];
        assert!(ratio > 3.0, "{errors:?}");
    }
    assert!(errors[4] < 1e-4, "{errors:?}");
}
