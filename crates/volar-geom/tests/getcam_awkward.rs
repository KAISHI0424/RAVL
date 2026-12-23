//! T204: `getcam` against AVL 3.52's GETCAM on awkward outlines (probe
//! `getcam_awkward`, scenario files in `tests/data/avl-quirks/getcam/`), each
//! called the same five ways as in `getcam_port`:
//!
//! - `corner`: a diamond whose nose point is repeated. SEGSPL splits the
//!   spline there, and AVL's leading-edge search and surface inversions run
//!   off into garbage (values near 1e14, NaN): VOLAR reproduces it.
//! - `upper_corner`: a repeated point on the upper surface (a corner).
//! - `open_te`: an open trailing edge.
//! - `lower_first`: points given clockwise (READBL's reversal happens in the
//!   reader; VOLAR's reader reverses them too).
//! - `circle`, `thin`, `coarse` (5 points), `reflex`.
//! - `large`: NACA 2412 times 70. Unnormalized, the surface searches start
//!   0.01 from the leading edge in arc length, whatever the size.
//! - `rotated`: 30 degrees nose down, so the leftmost point is not the nose.
//!
//! On Linux, where Rust and gfortran share the C library's `cos`, every value
//! must match bit for bit (NaN where AVL has NaN), with AVL's LEFIND and
//! SINVRT failures counted exactly. Elsewhere the stations' `cos` may differ
//! in the last bit, and a failing Newton iteration can blow that up, so only
//! calls where AVL reports no failure are compared, to 1e-12 relative to the
//! outline's size.

use volar_geom::airfoil::getcam;
use volar_io::coords::read_coordinates;
use volar_testdata::{probe_text, workspace_root};

const FILES: [&str; 10] = [
    "corner",
    "open_te",
    "lower_first",
    "circle",
    "thin",
    "large",
    "rotated",
    "coarse",
    "reflex",
    "upper_corner",
];

const CASES: [(bool, usize); 5] = [(true, 50), (false, 50), (true, 0), (true, 2), (false, 7)];

fn outline(id: usize) -> (Vec<f64>, Vec<f64>, bool) {
    let path = format!("tests/data/avl-quirks/getcam/{}.dat", FILES[id - 1]);
    let text = std::fs::read_to_string(workspace_root().join(path)).unwrap();
    let f = read_coordinates(&text.replace("\r\n", "\n")).unwrap();
    let (x, y) = f.points.iter().map(|p| (p[0], p[1])).unzip();
    (x, y, f.reversed)
}

struct Row {
    id: usize,
    case: usize,
    nc: usize,
    values: Vec<f64>,
    lefind_failed: bool,
    sinvrt_failures: usize,
}

fn rows() -> Vec<Row> {
    let text = probe_text("getcam_awkward").unwrap();
    let (mut lefind_failed, mut sinvrt_failures) = (false, 0);
    let mut rows = Vec::new();
    for line in text.lines().map(str::trim) {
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
        let (lnorm, nc_in, nc) = (v[2] == 1.0, v[3] as usize, v[4] as usize);
        let case = v[1] as usize;
        assert_eq!(CASES[case - 1], (lnorm, nc_in));
        assert_eq!(v.len(), 5 + 3 * nc);
        rows.push(Row {
            id: v[0] as usize,
            case,
            nc,
            values: v[5..].to_vec(),
            lefind_failed,
            sinvrt_failures,
        });
        (lefind_failed, sinvrt_failures) = (false, 0);
    }
    rows
}

#[test]
fn matches_avl_on_every_awkward_outline() {
    let rows = rows();
    assert_eq!(rows.len(), FILES.len() * CASES.len());
    let linux = volar_testdata::GLIBC_MATH;
    let (mut sinvrt_total, mut nan_total, mut compared) = (0, 0, 0);
    for (k, r) in rows.iter().enumerate() {
        assert_eq!((r.id, r.case), (k / 5 + 1, k % 5 + 1));
        let what = format!("{} case {}", FILES[r.id - 1], r.case);
        let (normalize, nc_in) = CASES[r.case - 1];
        let (x, y, _) = outline(r.id);
        let c = getcam(&x, &y, nc_in, normalize).unwrap();
        assert_eq!(c.x.len(), r.nc, "{what}");
        let failed = r.lefind_failed || r.sinvrt_failures > 0;
        if linux {
            assert_eq!(c.le_found, !r.lefind_failed, "{what}: LEFIND");
            assert_eq!(c.failed_inversions, r.sinvrt_failures, "{what}: SINVRT");
        } else if failed {
            continue;
        }
        let scale = if normalize {
            1.0
        } else {
            x.iter().chain(&y).fold(0.0f64, |m, v| m.max(v.abs()))
        };
        let got = c.x.iter().chain(&c.y).chain(&c.t);
        for (i, (g, w)) in got.zip(&r.values).enumerate() {
            let col = ["XC", "YC", "TC"][i / r.nc];
            let ok = if w.is_nan() {
                g.is_nan()
            } else if linux {
                g.to_bits() == w.to_bits()
            } else {
                (g - w).abs() <= 1e-12 * scale
            };
            assert!(ok, "{what}: {col}({}) {g:e} vs AVL {w:e}", i % r.nc + 1);
            nan_total += usize::from(w.is_nan());
        }
        sinvrt_total += r.sinvrt_failures;
        compared += 1;
    }
    if linux {
        assert_eq!(compared, 50);
        // AVL's garbage on the repeated nose point: NaN in two calls, and
        // many SINVRT failures in all.
        assert_eq!(nan_total, 110);
        assert!(sinvrt_total > 100, "{sinvrt_total}");
    }
}

/// The clockwise file reads reversed, and then gives the camber line of the
/// same NACA 2412 written counter-clockwise (`upper_corner`, which only adds
/// one repeated upper-surface point) to 1e-6.
#[test]
fn lower_surface_first_reads_reversed() {
    let (x, y, reversed) = outline(3);
    assert!(reversed);
    let (x0, y0, r0) = outline(10);
    assert!(!r0);
    let a = getcam(&x, &y, 50, true).unwrap();
    let b = getcam(&x0, &y0, 50, true).unwrap();
    for (p, q) in a.y.iter().chain(&a.t).zip(b.y.iter().chain(&b.t)) {
        assert!((p - q).abs() < 1e-6, "{p} vs {q}");
    }
}
