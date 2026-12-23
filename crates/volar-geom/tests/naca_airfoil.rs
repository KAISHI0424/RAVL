//! T2575: NACA 4- and 5-digit sections as airfoil coordinates, against
//! published ordinates, thin-airfoil theory, and AVL's own reading of them.

use std::f64::consts::PI;

use volar_geom::airfoil::section_airfoil;
use volar_geom::naca_airfoil::{Naca, five_digit_line};
use volar_geom::naca_shape::{TrailingEdge, surface_points};
use volar_geom::outline::closed_outline;

/// NACA 23012: (x upper, y upper, x lower, y lower) in percent chord, from
/// Public Domain Aeronautical Software, "Appendix III - 4 and 5 Digit
/// Sections" (https://www.pdas.com/sections45.html), the second table (see
/// `naca_published.rs`).
const NACA_23012: [(f64, f64, f64, f64); 26] = [
    (0.0000, 0.0000, 0.0000, 0.0000),
    (0.1608, 1.3218, 0.8392, -1.0247),
    (0.3479, 1.6492, 1.1521, -1.2095),
    (0.7633, 2.1869, 1.7367, -1.4737),
    (1.9156, 3.2145, 3.0844, -1.8827),
    (4.4265, 4.6629, 5.5735, -2.3534),
    (7.0506, 5.6673, 7.9494, -2.6843),
    (9.7114, 6.3750, 10.2886, -2.9727),
    (15.0005, 7.1838, 14.9995, -3.5065),
    (20.1264, 7.5029, 19.8736, -3.9694),
    (25.1312, 7.5961, 24.8688, -4.2835),
    (30.1325, 7.5461, 29.8675, -4.4544),
    (35.1313, 7.3826, 34.8687, -4.5117),
    (40.1281, 7.1266, 39.8719, -4.4766),
    (45.1232, 6.7940, 44.8768, -4.3648),
    (50.1169, 6.3969, 49.8831, -4.1885),
    (55.1093, 5.9450, 54.8907, -3.9574),
    (60.1008, 5.4456, 59.8992, -3.6789),
    (65.0912, 4.9044, 64.9088, -3.3586),
    (70.0809, 4.3255, 69.9191, -3.0005),
    (75.0698, 3.7116, 74.9302, -2.6074),
    (80.0579, 3.0642, 79.9421, -2.1808),
    (85.0453, 2.3833, 84.9547, -1.7208),
    (90.0320, 1.6682, 89.9680, -1.2265),
    (95.0178, 0.9168, 94.9822, -0.6959),
    (100.0028, 0.1260, 99.9972, -0.1260),
];

fn naca(d: &str) -> Naca {
    Naca::parse(d).unwrap()
}

#[test]
fn naca_23012_is_the_published_one() {
    let s = naca("23012");
    for (xu, yu, xl, yl) in NACA_23012 {
        let x = (xu + xl) / 200.0;
        let (u, l) = s.surface_points(x, TrailingEdge::Open);
        for (got, want) in [(u[0], xu), (u[1], yu), (l[0], xl), (l[1], yl)] {
            assert!((100.0 * got - want).abs() < 0.000_051, "{x}: {got} {want}");
        }
    }
    assert!((s.mean_line(0.0).1 - 0.3051).abs() < 0.000_05);
}

#[test]
fn four_digits_are_naca_shape_s() {
    for d in ["0012", "2412", "4415", "9940", "0912"] {
        let s = naca(d);
        for i in 0..=200 {
            let x = f64::from(i) / 200.0;
            for te in [TrailingEdge::Open, TrailingEdge::Closed] {
                assert_eq!(
                    s.surface_points(x, te),
                    surface_points(d.parse().unwrap(), x, te)
                );
            }
        }
    }
}

/// Glauert's coefficients `A0 + ...` of a mean line: (ideal lift
/// coefficient `pi A1`, quarter-chord moment `pi/4 (A2 - A1)`).
fn thin_airfoil(s: &Naca) -> (f64, f64) {
    let n = 200_000;
    let a = |k: f64| {
        (0..n)
            .map(|i| {
                let t = PI * (f64::from(i) + 0.5) / f64::from(n);
                s.mean_line(0.5 * (1.0 - t.cos())).1 * (k * t).cos()
            })
            .sum::<f64>()
            * 2.0
            / f64::from(n)
    };
    (PI * a(1.0), PI / 4.0 * (a(2.0) - a(1.0)))
}

/// What each line was made for: a design lift of 0.15 per unit of the first
/// digit, its top at 5 % chord per unit of the second, and no moment about
/// the quarter chord when reflexed. The tabulated constants are rounded.
#[test]
fn every_mean_line_does_what_its_digits_say() {
    let mut lines = 0;
    for position in 1..=5_u32 {
        for reflex in [0, 1] {
            if five_digit_line(position, reflex == 1).is_none() {
                assert_eq!((position, reflex), (1, 1));
                continue;
            }
            lines += 1;
            for lift in [1, 2, 6] {
                let s = naca(&format!("{lift}{position}{reflex}12"));
                let (z0, _) = s.mean_line(0.0);
                let (z1, _) = s.mean_line(1.0);
                assert!(z0.abs() < 1e-17 && z1.abs() < 1e-17, "{z0} {z1}");
                let (cl, cm) = thin_airfoil(&s);
                let want = 0.15 * f64::from(lift);
                assert!((cl / want - 1.0).abs() < 0.03, "{}: {cl}", s.name());
                if reflex == 1 {
                    assert!((cm / want).abs() < 0.005, "{}: {cm}", s.name());
                } else {
                    assert!(cm / want < -0.01, "{}: {cm}", s.name());
                }
                // The top is where the slope is 0.
                let p = 0.05 * f64::from(position);
                let (a, b) = (s.mean_line(p - 0.002).1, s.mean_line(p + 0.002).1);
                assert!(a > 0.0 && b < 0.0, "{}: {a} {b}", s.name());
            }
        }
    }
    assert_eq!(lines, 9);
}

/// Height, slope and curvature are continuous where the two parts meet, and
/// the slope is the height's derivative.
#[test]
fn the_two_parts_meet() {
    for position in 1..=5 {
        for reflexed in [false, true] {
            let Some(l) = five_digit_line(position, reflexed) else {
                continue;
            };
            let (a, b) = (l.at(l.r * (1.0 - 1e-12)), l.at(l.r));
            assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-11);
            for i in 1..100 {
                let (x, h) = (f64::from(i) / 100.0, 1e-5);
                let slope = (l.at(x + h).0 - l.at(x - h).0) / (2.0 * h);
                assert!((slope - l.at(x).1).abs() < 1e-7, "{position} {x}");
            }
        }
    }
}

#[test]
fn refused_designations() {
    let digits = "give the 4 or 5 digits of a NACA section, such as 2412 or 23012";
    for (d, why) in [
        ("", digits),
        ("012", digits),
        ("230120", digits),
        ("-2412", digits),
        ("2412a", digits),
        ("24.12", digits),
        ("2400", "the last two digits, the thickness, are 0"),
        ("23000", "the last two digits, the thickness, are 0"),
        (
            "2441",
            "the last two digits, the thickness, are at most 40 (% of the chord)",
        ),
        (
            "4012",
            "a camber (the first digit) needs its position (the second)",
        ),
        ("03012", "the first digit, the design lift, is 0"),
        (
            "63212",
            "the third digit is 0, or 1 for a reflexed mean line",
        ),
        (
            "20012",
            "the second digit, the camber's position, is 1 to 5",
        ),
        (
            "26012",
            "the second digit, the camber's position, is 1 to 5",
        ),
        (
            "21112",
            "a reflexed mean line has 2 to 5 as its second digit",
        ),
    ] {
        assert_eq!(Naca::parse(d), Err(format!("NACA {d}: {why}")));
    }
    assert_eq!(naca(" 23012 ").name(), "NACA 23012");
}

/// AVL's own reading of the outline (`AFILE`: camber slope at 50 stations)
/// is the mean line's slope, and the outline does not cross itself.
#[test]
fn avl_reads_the_mean_line_back() {
    for d in [
        "0012", "2412", "4415", "23012", "23015", "23112", "24018", "25112", "44012",
    ] {
        let s = naca(d);
        for te in [TrailingEdge::Open, TrailingEdge::Closed] {
            let p = s.coordinates(100, te);
            assert_eq!(p.len(), 199);
            assert_eq!(p[99], [0.0, 0.0]);
            assert_eq!(p[0], s.surface_points(1.0, te).0);
            assert_eq!(p[198], s.surface_points(1.0, te).1);
            let (x, y): (Vec<f64>, Vec<f64>) = p.iter().map(|q| (q[0], q[1])).unzip();
            let a = section_airfoil(&x, &y, [0.0, 1.0]).unwrap();
            let shape = a.into();
            closed_outline(&shape).unwrap();
            let volar_geom::section::SectionShape {
                x,
                slope,
                thickness,
                ..
            } = shape;
            // AVL's camber line lies midway between the points above one x,
            // the NACA one midway across the thickness: they differ where a
            // thick nose turns, and hardly behind it.
            let worst = |from: f64, to: f64| {
                let inside = (0..x.len()).filter(|&i| x[i] >= from && x[i] <= to);
                inside
                    .map(|i| (slope[i] - s.mean_line(x[i]).1).abs())
                    .fold(0.0, f64::max)
            };
            let t = f64::from(d[d.len() - 2..].parse::<i32>().unwrap()) / 100.0;
            assert!(worst(0.05, 0.95) < 0.06, "{d}: {}", worst(0.05, 0.95));
            assert!(worst(0.4, 0.95) < 0.003, "{d}: {}", worst(0.4, 0.95));
            let thickest = thickness.iter().copied().fold(0.0, f64::max);
            assert!((thickest / t - 1.0).abs() < 2e-3, "{d}: {thickest}");
        }
    }
}

/// T2580: another thickness keeps the mean line and scales the distance
/// between the surfaces, which the published formula makes proportional to
/// it; the digits' own thickness changes nothing.
#[test]
fn another_thickness_scales_the_published_one() {
    for d in ["0012", "2412", "4424", "23012", "23112"] {
        let own = Naca::parse(d).unwrap();
        let digits: f64 = d[d.len() - 2..].parse().unwrap();
        assert_eq!(own.clone().with_thickness(digits).unwrap(), own);
        for percent in [1e-3, 0.5, 6.0, 11.5, 12.25, 39.99, 40.0] {
            let s = own.clone().with_thickness(percent).unwrap();
            assert_eq!(s.name(), format!("NACA {d} at {percent} % thickness"));
            for te in [TrailingEdge::Open, TrailingEdge::Closed] {
                for k in 0..=200 {
                    let x = f64::from(k) / 200.0;
                    assert_eq!(s.mean_line(x), own.mean_line(x));
                    let (u, l) = s.surface_points(x, te);
                    let (u0, l0) = own.surface_points(x, te);
                    let ratio = percent / digits;
                    for i in 0..2 {
                        let (gap, gap0) = (u[i] - l[i], u0[i] - l0[i]);
                        assert!((gap - ratio * gap0).abs() <= 1e-15, "{d} {percent} {x}");
                        let (mid, mid0) = (u[i] + l[i], u0[i] + l0[i]);
                        assert!((mid - mid0).abs() <= 1e-15, "{d} {percent} {x}");
                    }
                }
            }
        }
        // A whole number of percent is the numbered section, bit for bit.
        let numbered = Naca::parse(&format!("{}18", &d[..d.len() - 2])).unwrap();
        let s = own.clone().with_thickness(18.0).unwrap();
        assert_eq!(
            s.coordinates(100, TrailingEdge::Open),
            numbered.coordinates(100, TrailingEdge::Open)
        );
        for bad in [
            0.0,
            -0.0,
            -12.0,
            40.000_001,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(
                own.clone().with_thickness(bad).unwrap_err(),
                format!(
                    "NACA {d}: a thickness of {bad} %: it is above 0 and at most 40 (% of the chord)"
                )
            );
        }
    }
}
