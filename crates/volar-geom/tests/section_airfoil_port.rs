//! T200: `section_airfoil` against the camber block of AVL 3.52's INPUT for
//! `AFILE` and `AIRFOIL` sections (probe `section_camber`): GETCAM, then AKIMA
//! at the x/c range's 50 stations, then NRMLIZ. Every airfoil file in the
//! sample runs folder (bodies left out) and the BFILE scenarios' `foil.dat`,
//! each with six x/c ranges: full, two partial ones, a short one, a single
//! point and a reversed one.
//!
//! On Linux, where Rust and gfortran share the C library's `cos` (used by
//! GETCAM's station spacing), every value must match bit for bit; elsewhere to
//! 1e-12 (the section is normalized to unit chord).

use proptest::prelude::*;
use volar_geom::airfoil::{AIRFOIL_STATIONS, SectionAirfoil, section_airfoil};
use volar_geom::spline::SplineError;
use volar_io::coords::read_coordinates;
use volar_testdata::{probe_text, workspace_root};

const FILES: [&str; 34] = [
    "a1", "ag35", "ag36", "ag37", "ag38", "ag40d", "ag41d", "ag42d", "ag43d", "ag45c", "ag46c",
    "ag47c", "b737a", "b737ab", "b737b", "b737c", "b737d", "d8f0c", "d8f1c", "d8f2c", "d8f3c",
    "da00", "da01", "da02", "da03", "da04", "da05", "ht22", "ht23", "n2412", "sd7037", "sub",
    "whitcomb", "q:foil",
];

const RANGES: [[f64; 2]; 6] = [
    [0.0, 1.0],
    [0.2, 0.8],
    [0.0, 0.6],
    [0.45, 0.55],
    [0.3, 0.3],
    [0.8, 0.2],
];

fn outline(id: usize) -> (Vec<f64>, Vec<f64>) {
    let name = FILES[id - 1];
    let path = match name.strip_prefix("q:") {
        Some(q) => format!("tests/data/avl-quirks/bfile/{q}.dat"),
        None => format!("reference/avl-3.52/runs/{name}.dat"),
    };
    let text = std::fs::read_to_string(workspace_root().join(&path)).unwrap();
    let f = read_coordinates(&text.replace("\r\n", "\n")).unwrap();
    f.points.iter().map(|p| (p[0], p[1])).unzip()
}

fn close(a: f64, b: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12
    }
}

fn columns(s: &SectionAirfoil) -> [&Vec<f64>; 7] {
    [
        &s.x,
        &s.slope,
        &s.thickness,
        &s.x_lower,
        &s.z_lower,
        &s.x_upper,
        &s.z_upper,
    ]
}

#[test]
fn matches_avl_on_every_file_and_range() {
    let text = probe_text("section_camber").unwrap();
    // No sample airfoil makes LEFIND or SINVRT fail: the probe printed only rows.
    let rows = volar_testdata::parse_probe(&text).unwrap();
    assert_eq!(rows.len(), FILES.len() * RANGES.len());
    const NAMES: [&str; 7] = [
        "XASEC", "SASEC", "TASEC", "XLASEC", "ZLASEC", "XUASEC", "ZUASEC",
    ];
    for (k, r) in rows.iter().enumerate() {
        let (id, range) = (r[0] as usize, r[1] as usize);
        assert_eq!((id, range), (k / 6 + 1, k % 6 + 1));
        assert_eq!([r[2], r[3]], RANGES[range - 1], "range {range}");
        assert_eq!(r.len(), 4 + 7 * AIRFOIL_STATIONS);
        let what = format!("{} {:?}", FILES[id - 1], RANGES[range - 1]);
        let (x, y) = outline(id);
        let s = section_airfoil(&x, &y, RANGES[range - 1]).unwrap();
        assert!(s.le_found && s.failed_inversions == 0, "{what}");
        for (c, col) in columns(&s).iter().enumerate() {
            assert_eq!(col.len(), AIRFOIL_STATIONS, "{what}");
            for (i, g) in col.iter().enumerate() {
                let w = r[4 + c * AIRFOIL_STATIONS + i];
                assert!(
                    close(*g, w),
                    "{what}: {}({}) {g:e} vs AVL {w:e}",
                    NAMES[c],
                    i + 1
                );
            }
        }
    }
}

/// Stations: 0 to 1 for any range of nonzero width (NRMLIZ), all 0 for a
/// single-point range; the surface points' x is the station before NRMLIZ.
#[test]
fn stations() {
    let (x, y) = outline(31);
    for range in RANGES {
        let s = section_airfoil(&x, &y, range).unwrap();
        assert_eq!(s.x_lower, s.x_upper);
        if range[0] == range[1] {
            assert!(s.x.iter().all(|&v| v == 0.0), "{range:?}");
            assert!(s.x_lower.iter().all(|&v| v == s.x_lower[0]));
        } else {
            assert_eq!((s.x[0], s.x[49]), (0.0, 1.0), "{range:?}");
            // x_lower spans the range on the unit-chord camber line.
            assert!((s.x_lower[0] - range[0]).abs() < 1e-12, "{range:?}");
            assert!((s.x_lower[49] - range[1]).abs() < 1e-12, "{range:?}");
        }
        for i in 0..AIRFOIL_STATIONS {
            let half = 0.5 * s.thickness[i];
            let zc = s.z_lower[i] + half;
            assert!((s.z_upper[i] - (zc + half)).abs() < 1e-15);
        }
    }
}

/// sd7037 over the full chord: positive camber slope ahead of the highest
/// camber point and negative behind it, thickness up to about 9.2%.
#[test]
fn sd7037_shape() {
    let (x, y) = outline(31);
    let s = section_airfoil(&x, &y, [0.0, 1.0]).unwrap();
    assert!(s.slope[1] > 0.0 && s.slope[48] < 0.0);
    let tmax = s.thickness.iter().cloned().fold(0.0, f64::max);
    assert!((tmax - 0.092).abs() < 0.002, "{tmax}");
    assert!(s.z_upper.iter().zip(&s.z_lower).all(|(u, l)| u >= l));
}

#[test]
fn errors_are_getcams() {
    assert_eq!(
        section_airfoil(&[1.0], &[0.0], [0.0, 1.0]),
        Err(SplineError::TooFewPoints)
    );
}

fn foil(thickness: f64, camber: f64, n: usize) -> (Vec<f64>, Vec<f64>) {
    let pi = std::f64::consts::PI;
    let pt = |x: f64, sign: f64| {
        let t = 5.0
            * thickness
            * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3)
                - 0.1015 * x.powi(4));
        (x, camber * 4.0 * x * (1.0 - x) + sign * t)
    };
    let upper = (0..n).map(|i| pt(0.5 * (1.0 + (pi * i as f64 / (n - 1) as f64).cos()), 1.0));
    let lower = (1..n).map(|i| pt(0.5 * (1.0 - (pi * i as f64 / (n - 1) as f64).cos()), -1.0));
    upper.chain(lower).unzip()
}

fn negated(v: &[f64]) -> Vec<f64> {
    v.iter().map(|a| -a).collect()
}

proptest! {
    /// Mirroring the outline in y negates slope, thickness and surface heights
    /// exactly, and leaves the stations alone.
    #[test]
    fn mirror_in_y(t in 0.04f64..0.2, m in -0.05f64..0.05, n in 15usize..60,
                   a in 0.0f64..1.0, b in 0.0f64..1.0) {
        let (x, y) = foil(t, m, n);
        let p = section_airfoil(&x, &y, [a, b]).unwrap();
        let q = section_airfoil(&x, &negated(&y), [a, b]).unwrap();
        prop_assert_eq!(&q.x, &p.x);
        prop_assert_eq!(&q.x_lower, &p.x_lower);
        prop_assert_eq!(q.slope, negated(&p.slope));
        prop_assert_eq!(q.thickness, negated(&p.thickness));
        prop_assert_eq!(q.z_lower, negated(&p.z_lower));
        prop_assert_eq!(q.z_upper, negated(&p.z_upper));
    }

    /// A parabolic camber line z = 4 m x (1 - x) has slope 4 m (1 - 2x): the
    /// sampled slope follows it closely away from the ends.
    #[test]
    fn parabolic_camber_slope(t in 0.04f64..0.15, m in -0.05f64..0.05) {
        let (x, y) = foil(t, m, 80);
        let s = section_airfoil(&x, &y, [0.0, 1.0]).unwrap();
        for i in 5..45 {
            let xs = s.x_lower[i];
            let want = 4.0 * m * (1.0 - 2.0 * xs);
            prop_assert!((s.slope[i] - want).abs() < 2e-3, "x {} slope {} vs {}", xs, s.slope[i], want);
        }
    }
}
