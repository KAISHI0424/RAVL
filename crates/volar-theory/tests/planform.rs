//! Planform checks (theory plan G1): the strips that VOLAR's port of AVL's
//! `MAKESURF` builds ([`surface_strips`]) add up to the textbook planform
//! of rectangular, tapered, swept, cranked and dihedral wings
//! ([`trapezoid_area`], [`trapezoid_mac`]).
//!
//! What the theory says and what the tests pin:
//!
//! - The span `Σ w` and, for a rectangular wing, the area `Σ w c` are exact
//!   for every panel count and spacing.
//! - With a tapered panel the strip chord is taken at the strip's control
//!   point. Equal spacing puts that point in the middle of the strip, so the
//!   area is exact (the midpoint rule is exact for a linear chord). Cosine
//!   spacing puts it in the middle in angle, θm = (k − 1/2) π / n, and the
//!   area is exact too: its error is proportional to
//!   `Σ (cos θ1 − cos θ2) cos θm = sin(Δθ/2) Σ sin 2θm = 0`. Only AVL's
//!   truncated π (3.1415926535 in SPACER) leaves up to 3e-11. Sine spacing
//!   (half the cosine range) has no such symmetry: its area converges as
//!   1/n², the midpoint-offset rate.
//! - Sweep and incidence don't change the area; dihedral does through the
//!   strip width, which AVL measures in the y-z plane.
//! - AVL's mean chord (`CAVESURF`, [`surface_area`]) is the mean geometric
//!   chord S/b, not the mean aerodynamic chord. The strips' `Σ w c² / Σ w c`
//!   converges to the MAC with the midpoint-rule error `-c'² w² / 12` per
//!   unit span, exactly as derived below.

use volar_geom::strips::{Strip, surface_area, surface_strips};
use volar_io::avl::parse_avl;
use volar_theory::analytic::{trapezoid_area, trapezoid_mac};

/// One `SECTION`: leading edge x, y, z, chord, incidence (degrees) and the
/// rest of the line (per-section `Nspan Sspace`, or empty).
struct Sec<'a>(f64, f64, f64, f64, f64, &'a str);

/// A one-surface `.avl` file. `span` is the surface's `Nspan Sspace` part
/// (empty for per-section spacing); `extra` goes after the surface's
/// spacing line (keywords such as `SCALE`).
fn wing_file(span: &str, extra: &str, secs: &[Sec]) -> String {
    let mut s =
        String::from("Planform test\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nSURFACE\nWing\n");
    s += &format!("8 1.0 {span}\n{extra}\n");
    for Sec(x, y, z, c, a, rest) in secs {
        s += &format!("SECTION\n{x} {y} {z} {c} {a} {rest}\n");
    }
    s
}

fn strips(span: &str, extra: &str, secs: &[Sec]) -> Vec<Strip> {
    let src = wing_file(span, extra, secs);
    let file = parse_avl(&src).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    assert_eq!(file.surfaces.len(), 1, "{src}");
    surface_strips(&file.surfaces[0]).unwrap()
}

fn sums(strips: &[Strip]) -> (f64, f64, f64) {
    let mut w = 0.0;
    let mut a = 0.0;
    let mut a2 = 0.0;
    for s in strips {
        w += s.width;
        a += s.width * s.chord;
        a2 += s.width * s.chord * s.chord;
    }
    (w, a, a2)
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

/// Every spacing parameter AVL documents (equal, cosine, sine, minus sine
/// and blends), and some outside the documented range.
const SPACINGS: [f64; 12] = [
    0.0, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 0.5, -0.5, 1.5, -2.5, 0.25,
];

/// Strip counts, from one strip to many.
const COUNTS: [usize; 9] = [1, 2, 3, 5, 8, 13, 40, 101, 250];

#[test]
fn rectangular_wing_span_and_area_are_exact_for_any_spacing() {
    let (b, c) = (4.3, 1.7);
    for sweep in [0.0, 2.5, -1.0] {
        for n in COUNTS {
            for ss in SPACINGS {
                let st = strips(
                    &format!("{n} {ss}"),
                    "",
                    &[
                        Sec(0.0, 0.0, 0.0, c, 0.0, ""),
                        Sec(sweep, b, 0.0, c, 3.0, ""),
                    ],
                );
                assert_eq!(st.len(), n);
                let (w, a, _) = sums(&st);
                let (s_area, cave) = surface_area(&st);
                assert_eq!(s_area, a);
                assert!(rel(w, b) <= 1e-14, "n {n} ss {ss}: span {w}");
                assert!(
                    rel(a, trapezoid_area(c, c, b)) <= 1e-14,
                    "n {n} ss {ss}: area {a}"
                );
                assert!(rel(cave, c) <= 1e-14, "n {n} ss {ss}: mean chord {cave}");
                for s in &st {
                    assert!(rel(s.chord, c) <= 2e-16, "chord {}", s.chord);
                    assert!(s.width > 0.0);
                }
            }
        }
    }
}

/// Equal, cosine and their blends (`Sspace` 0, ±1, ±3, ±0.5, 0.25): the
/// tapered, swept area is exact for every strip count (see the module
/// notes), to AVL's truncated-π level.
#[test]
fn tapered_wing_area_is_exact_with_equal_and_cosine_spacing() {
    let exact_spacings = [0.0, 1.0, -1.0, 3.0, -3.0, 0.5, -0.5, 0.25];
    let mut worst: f64 = 0.0;
    for (cr, ct, sweep, b) in [
        (2.0, 0.5, 0.8, 6.0),
        (1.0, 0.0, 0.3, 2.0),
        (0.4, 1.9, -0.7, 3.3),
    ] {
        for n in COUNTS {
            for ss in exact_spacings {
                let st = strips(
                    &format!("{n} {ss}"),
                    "",
                    &[
                        Sec(0.0, 0.0, 0.0, cr, 2.0, ""),
                        Sec(sweep, b, 0.0, ct, -4.0, ""),
                    ],
                );
                let (w, a, _) = sums(&st);
                let e = rel(a, trapezoid_area(cr, ct, b));
                assert!(rel(w, b) <= 1e-14, "n {n} ss {ss}: span {w}");
                assert!(e <= 1e-10, "n {n} ss {ss}: area error {e:e}");
                if n >= 8 {
                    assert!(e <= 1e-12, "n {n} ss {ss}: area error {e:e}");
                }
                worst = worst.max(e);
            }
        }
    }
    // The single-strip cosine case shows AVL's truncated pi, not round-off.
    assert!(worst > 1e-11, "worst {worst:e}");
}

#[test]
fn equal_spacing_puts_the_control_point_mid_strip() {
    for (cr, ct, sweep, b) in [
        (2.0, 0.6, 1.2, 5.0),
        (1.0, 0.0, 0.3, 2.0),
        (0.4, 1.9, -0.7, 3.3),
    ] {
        for n in COUNTS {
            let st = strips(
                &format!("{n} 0.0"),
                "",
                &[
                    Sec(0.0, 0.0, 0.0, cr, 2.0, ""),
                    Sec(sweep, b, 0.0, ct, -4.0, ""),
                ],
            );
            let (w, a, _) = sums(&st);
            assert!(rel(w, b) <= 1e-14, "n {n}: span {w}");
            assert!(
                rel(a, trapezoid_area(cr, ct, b)) <= 1e-13,
                "n {n}: area {a}"
            );
            // Control point in the middle of each strip.
            for s in &st {
                let mid = 0.5 * (s.chord1 + s.chord2);
                assert!((s.chord - mid).abs() <= 1e-14 * cr.max(ct), "n {n}");
            }
        }
    }
}

/// With sine spacing and its blends (`Sspace` ±2, 1.5, −2.5) each strip's
/// chord is taken off its middle without cosine's symmetry, so the area
/// error is O(1/n²): doubling n divides it by 4 (within 2% from n = 16).
#[test]
fn tapered_wing_area_converges_as_one_over_n_squared_with_sine_spacing() {
    let (cr, ct, b) = (2.0, 0.5, 6.0);
    let exact = trapezoid_area(cr, ct, b);
    for ss in [2.0, -2.0, 1.5, -2.5] {
        let err = |n: usize| {
            let st = strips(
                &format!("{n} {ss}"),
                "",
                &[
                    Sec(0.0, 0.0, 0.0, cr, 0.0, ""),
                    Sec(0.8, b, 0.0, ct, 0.0, ""),
                ],
            );
            sums(&st).1 - exact
        };
        let mut prev = err(8);
        assert!(
            prev.abs() > 1e-4 * exact,
            "ss {ss}: error {prev:e} should not vanish"
        );
        for n in [16, 32, 64, 128] {
            let e = err(n);
            let ratio = prev / e;
            assert!((ratio - 4.0).abs() < 0.08, "ss {ss}, n {n}: ratio {ratio}");
            assert!(
                (e * (n * n) as f64).abs() < 0.2 * exact,
                "ss {ss}, n {n}: {e:e}"
            );
            prev = e;
        }
    }
}

/// A cranked wing with dihedral and per-section spacing: each interval's
/// area is the trapezoid on its y-z length, exact with equal spacing.
#[test]
fn cranked_dihedral_wing_area_uses_the_yz_length() {
    let secs = |n1: usize, n2: usize| {
        let s1 = format!("{n1} 0.0");
        let s2 = format!("{n2} 0.0");
        (s1, s2)
    };
    for (n1, n2) in [(1, 1), (3, 7), (12, 5), (40, 60)] {
        let (s1, s2) = secs(n1, n2);
        let st = strips(
            "",
            "",
            &[
                Sec(0.0, 0.0, 0.0, 2.0, 1.0, &s1),
                Sec(0.3, 2.0, 0.2, 1.5, 0.0, &s2),
                Sec(1.1, 5.0, 1.4, 0.5, -2.0, ""),
            ],
        );
        assert_eq!(st.len(), n1 + n2);
        let l1 = (2.0f64 * 2.0 + 0.2 * 0.2).sqrt();
        let l2 = (3.0f64 * 3.0 + 1.2 * 1.2).sqrt();
        let (w, a, _) = sums(&st);
        assert!(rel(w, l1 + l2) <= 1e-14, "{n1},{n2}: {w}");
        let exact = trapezoid_area(2.0, 1.5, l1) + trapezoid_area(1.5, 0.5, l2);
        assert!(rel(a, exact) <= 1e-13, "{n1},{n2}: {a} vs {exact}");
        // Projected onto the x-y plane the area would be smaller: the strips
        // are not that.
        let projected = trapezoid_area(2.0, 1.5, 2.0) + trapezoid_area(1.5, 0.5, 3.0);
        assert!(a > projected * 1.01);
    }
}

/// `SCALE` multiplies the chords by the x factor and the span by the y and z
/// factors; `TRANSLATE` and `ANGLE` change nothing.
#[test]
fn scale_and_translate_act_as_the_planform_formula_says() {
    let base = [
        Sec(0.0, 0.0, 0.0, 1.5, 0.0, ""),
        Sec(0.6, 4.0, 0.0, 0.7, 0.0, ""),
    ];
    let (_, a0, _) = sums(&strips("10 0.0", "", &base));
    for (sx, sy, sz) in [
        (2.0, 1.0, 1.0),
        (1.0, 3.0, 1.0),
        (0.5, 0.25, 7.0),
        (1.3, 1.7, 0.9),
    ] {
        let extra = format!("SCALE\n{sx} {sy} {sz}\nTRANSLATE\n5.0 -2.0 3.0\nANGLE\n4.0");
        let (w, a, _) = sums(&strips("10 0.0", &extra, &base));
        assert!(rel(w, 4.0 * sy) <= 1e-14, "{sx},{sy},{sz}: span {w}");
        assert!(rel(a, a0 * sx * sy) <= 1e-13, "{sx},{sy},{sz}: area {a}");
    }
}

/// The strips' `Σ w c² / Σ w c` against the MAC. With equal spacing the
/// midpoint rule misses `∫c²` by exactly `n · w³ c'² / 12` (the quadratic's
/// midpoint error, `f'' w³ / 24` with `f'' = 2 c'²`), so the check is exact
/// to round-off, not a band.
#[test]
fn mean_aerodynamic_chord_from_strips_matches_the_midpoint_error() {
    for (cr, ct, b) in [
        (2.0, 0.6, 5.0),
        (1.0, 1.0, 3.0),
        (1.0, 0.0, 2.0),
        (0.4, 1.9, 3.3),
    ] {
        let mac = trapezoid_mac(cr, ct);
        let area = trapezoid_area(cr, ct, b);
        let slope = (ct - cr) / b;
        for n in COUNTS {
            let st = strips(
                &format!("{n} 0.0"),
                "",
                &[
                    Sec(0.0, 0.0, 0.0, cr, 0.0, ""),
                    Sec(1.0, b, 0.0, ct, 0.0, ""),
                ],
            );
            let (_, a, a2) = sums(&st);
            let w = b / n as f64;
            let predicted = mac * area - n as f64 * w * w * w * slope * slope / 12.0;
            assert!(
                rel(a2, predicted) <= 1e-13,
                "{cr},{ct}, n {n}: {a2} vs {predicted}"
            );
            let mac_err = b * w * w * slope * slope / (12.0 * area * mac);
            assert!(
                rel(a2 / a, mac) <= mac_err * (1.0 + 1e-9) + 1e-15,
                "{cr},{ct}, n {n}"
            );
            // AVL's mean chord is S/b, which equals the MAC only untapered.
            let (_, cave) = surface_area(&st);
            assert!(rel(cave, area / b) <= 1e-14);
            if cr != ct {
                assert!(rel(cave, mac) > 1e-3);
            }
        }
    }
}
