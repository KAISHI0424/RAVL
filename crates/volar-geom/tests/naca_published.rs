//! T600: the standard NACA 4-digit surfaces of `naca_shape` against the
//! published NACA 2412 and 4412 ordinates.
//!
//! Source: Public Domain Aeronautical Software, "Appendix III - 4 and 5
//! Digit Sections" (https://www.pdas.com/sections45.html), the tables of
//! Abbott and von Doenhoff's *Theory of Wing Sections*, Appendix III,
//! recomputed to 4 decimals of percent chord. Each section has two
//! tables; these are the second ones, which list the upper and lower
//! points of each mean-line station (0, 0.5, 0.75, 1.25, 2.5, 5, 7.5, 10,
//! 15, ..., 100 % chord), so the station is the mean of the two x values.
//! The first tables (both surfaces at the round stations) are interpolated
//! from these: near the leading edge they differ from the exact surfaces
//! by up to 0.005 % chord, so they are not used here.
//!
//! The published sections have the open trailing edge. Every value must
//! match to half a unit of the table's last digit: 0.00005 % chord.

use volar_geom::naca_shape::{TrailingEdge, surface_points};

/// Mean-line stations of the tables, in percent chord.
const STATIONS: [f64; 26] = [
    0.0, 0.5, 0.75, 1.25, 2.5, 5.0, 7.5, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0,
    55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0, 95.0, 100.0,
];

/// NACA 2412: (x upper, y upper, x lower, y lower), percent chord.
const NACA_2412: [(f64, f64, f64, f64); 26] = [
    (0.0000, 0.0000, 0.0000, 0.0000),
    (0.3800, 1.2651, 0.6200, -1.1657),
    (0.6050, 1.5521, 0.8950, -1.4035),
    (1.0674, 2.0081, 1.4326, -1.7620),
    (2.2559, 2.8455, 2.7441, -2.3611),
    (4.6901, 4.0099, 5.3099, -3.0724),
    (7.1599, 4.8658, 7.8401, -3.5064),
    (9.6498, 5.5447, 10.3502, -3.7947),
    (14.6666, 6.5535, 15.3334, -4.1160),
    (19.7135, 7.2304, 20.2865, -4.2304),
    (24.7774, 7.6558, 25.2226, -4.2183),
    (29.8500, 7.8749, 30.1500, -4.1249),
    (34.9256, 7.9169, 35.0744, -3.9794),
    (40.0000, 7.8030, 40.0000, -3.8030),
    (45.0310, 7.5668, 44.9690, -3.5945),
    (50.0588, 7.2381, 49.9412, -3.3493),
    (55.0825, 6.8267, 54.9175, -3.0767),
    (60.1014, 6.3400, 59.8986, -2.7845),
    (65.1147, 5.7837, 64.8853, -2.4781),
    (70.1221, 5.1619, 69.8779, -2.1619),
    (75.1228, 4.4774, 74.8772, -1.8385),
    (80.1165, 3.7316, 79.8835, -1.5094),
    (85.1025, 2.9250, 84.8975, -1.1750),
    (90.0803, 2.0566, 89.9197, -0.8344),
    (95.0492, 1.1245, 94.9508, -0.4856),
    (100.0084, 0.1257, 99.9916, -0.1257),
];

/// NACA 4412: (x upper, y upper, x lower, y lower), percent chord.
const NACA_4412: [(f64, f64, f64, f64); 26] = [
    (0.0000, 0.0000, 0.0000, 0.0000),
    (0.2634, 1.2975, 0.7366, -1.0988),
    (0.4641, 1.6057, 1.0359, -1.3085),
    (0.8898, 2.1054, 1.6102, -1.6132),
    (2.0181, 3.0543, 2.9819, -2.0856),
    (4.3872, 4.4390, 5.6128, -2.5640),
    (6.8264, 5.5049, 8.1736, -2.7862),
    (9.3054, 6.3810, 10.6946, -2.8810),
    (14.3370, 7.7414, 15.6630, -2.8664),
    (19.4291, 8.7091, 20.5709, -2.7091),
    (24.5557, 9.3621, 25.4443, -2.4871),
    (29.7003, 9.7442, 30.2997, -2.2442),
    (34.8513, 9.8843, 35.1487, -2.0093),
    (40.0000, 9.8030, 40.0000, -1.8030),
    (45.0620, 9.5526, 44.9380, -1.6082),
    (50.1176, 9.1816, 49.8824, -1.4038),
    (55.1650, 8.6997, 54.8350, -1.1997),
    (60.2026, 8.1144, 59.7974, -1.0033),
    (65.2292, 7.4317, 64.7708, -0.8206),
    (70.2437, 6.6558, 69.7563, -0.6558),
    (75.2451, 5.7897, 74.7549, -0.5119),
    (80.2323, 4.8350, 79.7677, -0.3906),
    (85.2042, 3.7924, 84.7958, -0.2924),
    (90.1599, 2.6611, 89.8401, -0.2166),
    (95.0979, 1.4395, 94.9021, -0.1617),
    (100.0167, 0.1249, 99.9833, -0.1249),
];

/// Half a unit of the tables' last digit, in percent chord.
const HALF_DIGIT: f64 = 0.00005;

fn check(designation: i32, table: &[(f64, f64, f64, f64); 26]) {
    let mut worst = 0.0_f64;
    for (&station, &(xu, yu, xl, yl)) in STATIONS.iter().zip(table) {
        // The table's own station: the mean of the two x values, to the
        // table's precision (an integrity check of the transcription).
        assert!(
            ((xu + xl) / 2.0 - station).abs() <= HALF_DIGIT,
            "NACA {designation} station {station}: table x values {xu}, {xl}"
        );
        let (upper, lower) = surface_points(designation, station / 100.0, TrailingEdge::Open);
        for (what, mine, published) in [
            ("x upper", upper[0], xu),
            ("y upper", upper[1], yu),
            ("x lower", lower[0], xl),
            ("y lower", lower[1], yl),
        ] {
            let err = (100.0 * mine - published).abs();
            worst = worst.max(err);
            assert!(
                err <= HALF_DIGIT,
                "NACA {designation} station {station} % {what}: {} vs published {published}",
                100.0 * mine
            );
        }
    }
    // The match is not loose: some value uses most of the half digit,
    // so a table read with the wrong rounding would show up.
    assert!(
        worst > 0.2 * HALF_DIGIT,
        "NACA {designation}: worst {worst:e}"
    );
}

#[test]
fn naca_2412_matches_the_published_ordinates() {
    check(2412, &NACA_2412);
}

#[test]
fn naca_4412_matches_the_published_ordinates() {
    check(4412, &NACA_4412);
}

#[test]
fn the_closed_trailing_edge_misses_the_published_aft_ordinates() {
    // The comparison can tell the two trailing edges apart: the closed
    // form is off by y_t(1) = 0.126 % chord times 0.95^4 at 95 % chord.
    for (designation, table) in [(2412, &NACA_2412), (4412, &NACA_4412)] {
        let (upper, _) = surface_points(designation, 0.95, TrailingEdge::Closed);
        assert!(
            (100.0 * upper[1] - table[24].1).abs() > 0.09,
            "NACA {designation}"
        );
    }
}
