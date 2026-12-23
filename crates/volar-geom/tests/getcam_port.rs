//! T035: `getcam` against AVL 3.52's GETCAM (probe `getcam`), on every airfoil
//! and body file in the sample runs folder and the small body files of the
//! BFILE scenarios, each called five ways (normalized or not; 50, 0 (= 30), 2
//! and 7 points). The files are read with VOLAR's reader, which gives READBL's
//! points bit for bit (T165).
//!
//! On Linux, where Rust and gfortran share the C library's `cos`, every value
//! must match bit for bit. Other systems' `cos` may differ in the last bit, so
//! there values must agree to 1e-12 relative to the outline's size. AVL's
//! warnings must match too: a LEFIND failure is `le_found == false`, and each
//! SINVRT failure counts in `failed_inversions`.

use proptest::prelude::*;
use volar_geom::airfoil::{Camber, GETCAM_DEFAULT_POINTS, getcam};
use volar_geom::spline::SplineError;
use volar_io::coords::read_coordinates;
use volar_testdata::{probe_text, workspace_root};

/// The probe's files, in its order (IDs 1 to 40).
const FILES: [&str; 40] = [
    "a1",
    "ag35",
    "ag36",
    "ag37",
    "ag38",
    "ag40d",
    "ag41d",
    "ag42d",
    "ag43d",
    "ag45c",
    "ag46c",
    "ag47c",
    "b737a",
    "b737ab",
    "b737b",
    "b737c",
    "b737d",
    "d8f0c",
    "d8f1c",
    "d8f2c",
    "d8f3c",
    "da00",
    "da01",
    "da02",
    "da03",
    "da04",
    "da05",
    "fuseBD",
    "fuseSupra",
    "ht22",
    "ht23",
    "n2412",
    "sd7037",
    "sub",
    "whitcomb",
    "q:p2",
    "q:p3",
    "q:pod",
    "q:pod2",
    "q:foil",
];

/// The probe's cases: (normalize, points asked for).
const CASES: [(bool, usize); 5] = [(true, 50), (false, 50), (true, 0), (true, 2), (false, 7)];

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

struct Row {
    id: usize,
    case: usize,
    lnorm: bool,
    nc_in: usize,
    nc: usize,
    values: Vec<f64>,
    lefind_failed: bool,
    sinvrt_failures: usize,
}

fn rows() -> Vec<Row> {
    let text = probe_text("getcam").unwrap();
    let (mut lefind_failed, mut sinvrt_failures) = (false, 0);
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "** LEFIND: Leading edge not found.  Continuing..." {
            lefind_failed = true;
            continue;
        }
        if line == "SINVRT: spline inversion failed.  Continuing..." {
            sinvrt_failures += 1;
            continue;
        }
        let v: Vec<f64> = line
            .split_whitespace()
            .map(|t| {
                t.parse()
                    .unwrap_or_else(|_| panic!("unexpected line: {line}"))
            })
            .collect();
        let nc = v[4] as usize;
        assert_eq!(v.len(), 5 + 3 * nc, "row {line:.40}");
        rows.push(Row {
            id: v[0] as usize,
            case: v[1] as usize,
            lnorm: v[2] == 1.0,
            nc_in: v[3] as usize,
            nc,
            values: v[5..].to_vec(),
            lefind_failed,
            sinvrt_failures,
        });
        (lefind_failed, sinvrt_failures) = (false, 0);
    }
    rows
}

fn close(a: f64, b: f64, scale: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale
    }
}

#[test]
fn matches_avl_on_every_file_and_case() {
    let rows = rows();
    assert_eq!(rows.len(), FILES.len() * CASES.len());
    let (mut lefind_fails, mut sinvrt_fails) = (0, 0);
    for (k, r) in rows.iter().enumerate() {
        let what = format!("{} case {}", FILES[r.id - 1], r.case);
        assert_eq!((r.id, r.case), (k / 5 + 1, k % 5 + 1), "{what}");
        let (normalize, nc_in) = CASES[r.case - 1];
        assert_eq!((r.lnorm, r.nc_in), (normalize, nc_in), "{what}");
        let (x, y) = outline(r.id);
        let c = getcam(&x, &y, nc_in, normalize).unwrap();
        assert_eq!(c.x.len(), r.nc, "{what}");
        assert_eq!((c.y.len(), c.t.len()), (r.nc, r.nc), "{what}");
        assert_eq!(c.le_found, !r.lefind_failed, "{what}: LEFIND");
        assert_eq!(c.failed_inversions, r.sinvrt_failures, "{what}: SINVRT");
        // Size of the outline (or 1 once normalized), for the tolerance.
        let scale = if normalize {
            1.0
        } else {
            x.iter().chain(&y).fold(0.0f64, |m, v| m.max(v.abs()))
        };
        let got = c.x.iter().chain(&c.y).chain(&c.t);
        for (i, (g, w)) in got.zip(&r.values).enumerate() {
            let (col, j) = (["XC", "YC", "TC"][i / r.nc], i % r.nc + 1);
            assert!(
                close(*g, *w, scale),
                "{what}: {col}({j}) {g:e} vs AVL {w:e}"
            );
        }
        lefind_fails += usize::from(!c.le_found);
        sinvrt_fails += c.failed_inversions;
    }
    // The probe covers both of AVL's failure messages: LEFIND fails on the
    // straight 2-point outline (all 5 cases), SINVRT twice on the 3-point
    // outline with 2 stations.
    assert_eq!((lefind_fails, sinvrt_fails), (5, 2));
}

/// GETCAM's default of 30 points, and the size of the other cases.
#[test]
fn point_counts() {
    assert_eq!(GETCAM_DEFAULT_POINTS, 30);
    let (x, y) = outline(33);
    for (nc, want) in [(0, 30), (1, 1), (2, 2), (50, 50), (499, 499)] {
        let c = getcam(&x, &y, nc, true).unwrap();
        assert_eq!((c.x.len(), c.y.len(), c.t.len()), (want, want, want));
    }
    // One station: only the leading edge, with no thickness.
    let c = getcam(&x, &y, 1, true).unwrap();
    assert_eq!(c.t, vec![0.0]);
}

/// The 3-point body of the BFILE scenario `b07_three_points`: AVL's body
/// length 3.078016 (printed by FB) is the thread line's span, from the splined
/// leading edge at x = -0.0780156 to the trailing edge at x = 3.
#[test]
fn three_point_body_length() {
    let (x, y) = outline(37);
    let c = getcam(&x, &y, 50, false).unwrap();
    let length = c.x[49] - c.x[0];
    assert_eq!(format!("{length:.6}"), "3.078016");
    assert_eq!(c.x[49], 3.0);
}

/// sd7037, normalized: the leading edge at 0 and the trailing edge at 1, the
/// thickness positive (the file runs over the upper surface first) and about
/// 9.2% at its thickest, the camber small and positive.
#[test]
fn sd7037_shape() {
    let (x, y) = outline(33);
    let c = getcam(&x, &y, 50, true).unwrap();
    assert!(c.x[0].abs() < 1e-15 && (c.x[49] - 1.0).abs() < 1e-15);
    assert!(c.x.windows(2).all(|w| w[1] > w[0]));
    assert!(c.t[1..49].iter().all(|&t| t > 0.0));
    let tmax = c.t.iter().cloned().fold(0.0, f64::max);
    assert!((tmax - 0.092).abs() < 0.002, "{tmax}");
    assert!(c.y[1..49].iter().all(|&y| y > 0.0 && y < 0.04));
}

#[test]
fn too_few_points_is_an_error() {
    assert_eq!(getcam(&[], &[], 50, true), Err(SplineError::TooFewPoints));
    assert_eq!(
        getcam(&[1.0], &[0.0], 50, true),
        Err(SplineError::TooFewPoints)
    );
    let dup = getcam(&[1.0, 1.0, 0.0], &[0.0, 0.0, 0.0], 5, false);
    assert_eq!(dup, Err(SplineError::FirstPointDuplicated));
}

#[test]
#[should_panic(expected = "different lengths")]
fn mismatched_lengths_panic() {
    let _ = getcam(&[1.0, 0.0], &[0.0], 5, false);
}

/// A NACA 4-digit-like outline from the trailing edge over the upper surface
/// to the leading edge and back, with `n` points per surface.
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
    /// Mirroring the outline in y (y -> -y) mirrors the camber and thickness
    /// exactly: the stations and the warnings stay the same.
    #[test]
    fn mirror_in_y(t in 0.04f64..0.2, m in -0.05f64..0.05, n in 15usize..60,
                   nc in 2usize..60, normalize in any::<bool>()) {
        let (x, y) = foil(t, m, n);
        let a = getcam(&x, &y, nc, normalize).unwrap();
        let b = getcam(&x, &negated(&y), nc, normalize).unwrap();
        prop_assert_eq!(&b.x, &a.x);
        prop_assert_eq!(b.y, negated(&a.y));
        prop_assert_eq!(b.t, negated(&a.t));
        prop_assert_eq!((b.le_found, b.failed_inversions), (a.le_found, a.failed_inversions));
    }

    /// Normalizing removes the outline's size and position: scaling by `k` and
    /// shifting in x gives the same normalized camber and thickness, to
    /// rounding. (Without normalizing this does not hold: the surface searches
    /// start 0.01 either side of the leading edge in arc length, whatever the
    /// outline's size, so on a large outline they can land on the other
    /// surface, as in AVL.)
    #[test]
    fn scale_and_shift(t in 0.04f64..0.2, m in -0.05f64..0.05, n in 15usize..60,
                       k in 0.01f64..100.0, dx in -10.0f64..10.0) {
        let (x, y) = foil(t, m, n);
        let xs: Vec<f64> = x.iter().map(|v| v * k + dx * k).collect();
        let ys: Vec<f64> = y.iter().map(|v| v * k).collect();
        let a: Camber = getcam(&x, &y, 50, true).unwrap();
        let b = getcam(&xs, &ys, 50, true).unwrap();
        for (p, q) in a.x.iter().chain(&a.y).chain(&a.t).zip(b.x.iter().chain(&b.y).chain(&b.t)) {
            prop_assert!((p - q).abs() < 1e-9, "{} vs {}", p, q);
        }
    }

    /// A symmetric outline has zero camber, to rounding, and thickness that
    /// grows from the leading edge.
    #[test]
    fn symmetric_has_no_camber(t in 0.04f64..0.2, n in 15usize..60, nc in 2usize..60) {
        let (x, y) = foil(t, 0.0, n);
        let c = getcam(&x, &y, nc, true).unwrap();
        prop_assert!(c.le_found);
        prop_assert_eq!(c.failed_inversions, 0);
        for v in &c.y {
            prop_assert!(v.abs() < 1e-12, "camber {}", v);
        }
        prop_assert!(c.t[1] > 0.0);
    }
}
