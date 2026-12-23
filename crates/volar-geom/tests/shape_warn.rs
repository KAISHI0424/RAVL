//! T202: AVL's messages while it samples each airfoil and body shape
//! (`GETCAM`, then `AKIMA` for an airfoil) when the shape's line comes:
//! `LEFIND` and `SINVRT` failures become warnings, `SEGSPL` stops and
//! `AKIMA` hangs become errors.
//!
//! Each file in `tests/data/avl-quirks/shape-warn/` was loaded in that folder
//! with `printf 'LOAD <name>.avl\nQUIT\n' | reference/build/avl-3.52/bin/avl`
//! (`GFORTRAN_UNBUFFERED_ALL=y`, 10 s timeout); `shape-warn.txt` records the
//! outcome and AVL's LEFIND (L) and SINVRT (S) messages in log order.

use proptest::prelude::*;
use volar_geom::airfoil::{AIRFOIL_STATIONS, BODY_STATIONS, getcam, lefind, normit};
use volar_geom::input::{LEFIND_MESSAGE, SINVRT_MESSAGE, check_shape, load_avl_bytes};
use volar_geom::interp::{akima, akima_hangs};
use volar_geom::spline::{scalc, segspl, seval, sinvrt};
use volar_io::avl::{ShapeKind, ShapePoints};
use volar_testdata::{sample_cases, sample_path, workspace_root};

fn dir() -> std::path::PathBuf {
    workspace_root().join("tests/data/avl-quirks/shape-warn")
}

/// `L S*3` as single messages: `["L", "S", "S", "S"]`.
fn expand(seq: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tok in seq.split_whitespace() {
        match tok.split_once('*') {
            Some((m, n)) => {
                let n: usize = n.parse().unwrap();
                out.extend(std::iter::repeat_n(m.to_string(), n));
            }
            None => out.push(tok.to_string()),
        }
    }
    out
}

/// VOLAR's shape warnings as AVL's messages, in line order.
fn messages(w: &[volar_io::Warning]) -> Vec<String> {
    let mut out = Vec::new();
    for w in w {
        if w.message.contains(LEFIND_MESSAGE) {
            out.push("L".to_string());
        } else if w.message.contains(SINVRT_MESSAGE) {
            let n: usize = w
                .message
                .split(&format!("{SINVRT_MESSAGE}\" "))
                .nth(1)
                .and_then(|r| r.split(' ').next())
                .unwrap()
                .parse()
                .unwrap();
            out.extend(std::iter::repeat_n("S".to_string(), n));
        }
    }
    out
}

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn every_scenario_matches_avls_log() {
    let log = std::fs::read_to_string(dir().with_file_name("shape-warn.txt")).unwrap();
    let (mut seen, mut stops) = (0, 0);
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let line = line.trim_end_matches('\r');
        let (name, rest) = line.split_once(' ').unwrap();
        let (outcome, seq) = rest.rsplit_once(':').unwrap();
        let bytes = std::fs::read(dir().join(format!("{name}.avl"))).unwrap();
        let src = String::from_utf8(bytes.clone())
            .unwrap()
            .replace("\r\n", "\n");
        let src_lines: Vec<&str> = src.lines().collect();
        let got = load_avl_bytes(&bytes, &dir());
        if outcome == "loads" {
            let f = got.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(
                messages(&f.warnings),
                expand(seq),
                "{name}: {:?}",
                f.warnings
            );
            for w in f
                .warnings
                .iter()
                .filter(|w| w.message.contains("AVL 3.52 prints"))
            {
                // Named on the AIRFOIL line, or the file-name line of an
                // AFILE or BFILE, with the shape's kind.
                let here = src_lines[w.line - 1];
                let before = src_lines[w.line - 2];
                let kind = if here.starts_with("AIRFOIL") || before.starts_with("AFILE") {
                    "airfoil: "
                } else {
                    assert!(before.starts_with("BFILE"), "{name}: {w:?}");
                    "body shape: "
                };
                assert!(w.message.starts_with(kind), "{name}: {w:?}");
            }
            // Only shape warnings, T232's and T234's body ones and T277's
            // leftover outline (s18's Tail): these files are otherwise clean.
            assert!(
                f.warnings
                    .iter()
                    .all(|w| w.message.contains("AVL 3.52 prints")
                        || w.message.contains("has zero volume as AVL builds it")
                        || w.message
                            .contains("has a negative surface area as AVL builds it")
                        || (name == "s18_mixed"
                            && w.message.contains("left over from an earlier surface"))),
                "{name}: {:?}",
                f.warnings
            );
        } else if let Some(msg) = outcome.strip_prefix("stops ") {
            let e = got.expect_err(name);
            assert!(
                squeeze(&e.message).contains(&format!("\"{msg}\" and stops")),
                "{name}: {e:?}"
            );
            // On the AIRFOIL line, or the file-name line of an AFILE or
            // BFILE, with the shape's kind.
            let kind = if src_lines[e.line - 1].starts_with("AIRFOIL")
                || src_lines[e.line - 2].starts_with("AFILE")
            {
                "airfoil: "
            } else {
                assert!(src_lines[e.line - 2].starts_with("BFILE"), "{name}: {e:?}");
                "body shape: "
            };
            assert!(e.message.starts_with(kind), "{name}: {e:?}");
            assert!(expand(seq).is_empty());
            stops += 1;
        } else {
            assert_eq!(outcome, "hangs", "{name}");
            let e = got.expect_err(name);
            assert!(e.message.contains("AVL 3.52 hangs on it"), "{name}: {e:?}");
            assert!(
                src_lines[e.line - 1].starts_with("AIRFOIL"),
                "{name}: {e:?}"
            );
            // AVL printed GETCAM's messages before it hung in AKIMA.
            let pts: Vec<[f64; 2]> = src_lines[e.line..]
                .iter()
                .take_while(|l| !l.starts_with("SECTION"))
                .map(|l| {
                    let v: Vec<f64> = l.split_whitespace().map(|t| t.parse().unwrap()).collect();
                    [v[0], v[1]]
                })
                .collect();
            let x: Vec<f64> = pts.iter().map(|p| p[0]).collect();
            let y: Vec<f64> = pts.iter().map(|p| p[1]).collect();
            let c = getcam(&x, &y, 50, true).unwrap();
            let mut ours = Vec::new();
            if !c.le_found {
                ours.push("L".to_string());
            }
            ours.extend(std::iter::repeat_n("S".to_string(), c.failed_inversions));
            assert_eq!(ours, expand(seq), "{name}");
        }
        seen += 1;
    }
    // T202's 18 files and T231's 7 SEGSPL stops (first and last point, in
    // AIRFOIL, AFILE (clockwise too) and BFILE).
    assert_eq!((seen, stops), (25, 8));
}

/// The scenario shapes, with AVL's messages for each (`shape-warn/`).
fn scenario_shapes() -> Vec<(Vec<[f64; 2]>, ShapeKind, &'static str)> {
    use ShapeKind::{Airfoil, Body};
    vec![
        (vec![[1.0, 0.0], [0.0, 0.0]], Airfoil, "L"),
        (vec![[1.0, 0.0], [0.5, 0.0], [0.0, 0.0]], Airfoil, "L"),
        (
            vec![
                [1.0, 0.0],
                [0.5, 0.1],
                [0.9, 0.2],
                [0.1, 0.1],
                [0.0, 0.0],
                [0.5, -0.1],
                [1.0, 0.0],
            ],
            Airfoil,
            "S",
        ),
        (
            vec![
                [1.0, 0.0],
                [0.2, 0.05],
                [0.8, 0.1],
                [0.2, 0.15],
                [0.8, 0.2],
                [0.0, 0.0],
                [1.0, -0.1],
            ],
            Airfoil,
            "S",
        ),
        (
            vec![
                [1.0, 0.0],
                [0.5, 0.3],
                [0.0, 0.0],
                [-0.5, 0.3],
                [0.0, 0.6],
                [0.5, 0.3],
                [0.0, 0.0],
                [0.5, -0.1],
                [1.0, 0.0],
            ],
            Airfoil,
            "S",
        ),
        (vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]], Body, "L"),
        (
            vec![
                [3.0, 0.0],
                [1.5, 0.3],
                [2.7, 0.6],
                [0.3, 0.3],
                [0.0, 0.0],
                [1.5, -0.3],
                [3.0, 0.0],
            ],
            Body,
            "S",
        ),
        (vec![[0.0, 0.0], [0.0, 1.0], [0.0, 2.0]], Body, "L S*98"),
        (
            vec![
                [4.0, 0.0],
                [3.0, 0.3],
                [1.0, 0.3],
                [0.0, 0.0],
                [1.0, -0.3],
                [3.0, -0.3],
                [4.0, 0.0],
            ],
            Body,
            "",
        ),
    ]
}

/// The only step of `GETCAM` that is not exact IEEE arithmetic is the cosine
/// of its stations, which libms may round differently. On shapes with some
/// curvature the messages don't change when every point moves by up to
/// about 9 ulps, so a station's last bit can't change them either.
#[test]
fn curved_scenario_counts_survive_last_bit_changes() {
    for (k, (pts, kind, seq)) in scenario_shapes().into_iter().enumerate() {
        if seq == "L" {
            continue; // straight lines: see the next test
        }
        for trial in 0..50u32 {
            // A fixed pseudo-random factor within 1e-15 of 1 per value.
            let wiggle = |v: f64, j: u32| {
                let h = (trial * 7919 + j * 104_729 + k as u32 * 31) % 2001;
                v * (1.0 + (f64::from(h) - 1000.0) * 1e-18)
            };
            let moved: Vec<[f64; 2]> = pts
                .iter()
                .enumerate()
                .map(|(j, p)| [wiggle(p[0], 2 * j as u32), wiggle(p[1], 2 * j as u32 + 1)])
                .collect();
            let w = check_shape(&ShapePoints {
                kind,
                line: 1,
                points: if trial == 0 { &pts } else { &moved },
                x_range: None,
            })
            .unwrap();
            assert_eq!(messages(&w), expand(seq), "shape {k} trial {trial}");
        }
    }
}

/// On a straight line `LEFIND` fails in exact arithmetic (its second
/// derivative is 0; no libm involved), so it fails on every system. Then
/// `GETCAM`'s inversions, chained from the fallback leading edge as `GETCAM`
/// chains them, converge at every station moved by up to 4 ulps either way.
#[test]
fn straight_line_counts_hold_for_any_station_rounding() {
    for (k, (pts, kind, seq)) in scenario_shapes().into_iter().enumerate() {
        if seq != "L" {
            continue;
        }
        let mut x: Vec<f64> = pts.iter().map(|p| p[0]).collect();
        let mut y: Vec<f64> = pts.iter().map(|p| p[1]).collect();
        let mut s = scalc(&x, &y);
        let xp = segspl(&x, &s).unwrap();
        let le = lefind(&x, &xp, &s);
        assert!(!le.found, "shape {k}");
        let sle = if kind == ShapeKind::Airfoil {
            normit(le.s, &mut x, &xp, &mut y, &mut s)
        } else {
            le.s
        };
        let n = x.len();
        let xle = seval(sle, &x, &xp, &s);
        let xte = 0.5 * (x[0] + x[n - 1]);
        let nc = if kind == ShapeKind::Airfoil {
            AIRFOIL_STATIONS
        } else {
            BODY_STATIONS
        };
        for ulps in -4i64..=4 {
            let (mut su, mut sl) = (sle - 0.01, sle + 0.01);
            for i in 2..=nc {
                let c = (std::f64::consts::PI * ((i - 1) as f64) / ((nc - 1) as f64)).cos();
                let c = f64::from_bits((c.to_bits() as i64 + ulps) as u64);
                let xout = xle + (xte - xle) * 0.5 * (1.0 - c);
                let u = sinvrt(su, xout, &x, &xp, &s);
                let l = sinvrt(sl, xout, &x, &xp, &s);
                assert!(
                    u.converged && l.converged,
                    "shape {k} station {i} ulps {ulps}"
                );
                (su, sl) = (u.s, l.s);
            }
        }
    }
}

#[test]
fn the_samples_give_no_shape_messages() {
    let runs = sample_path("");
    let mut n = 0;
    for case in sample_cases() {
        let bytes = std::fs::read(runs.join(format!("{case}.avl"))).unwrap();
        let f = load_avl_bytes(&bytes, &runs).unwrap();
        assert!(
            f.warnings
                .iter()
                .all(|w| !w.message.contains("AVL 3.52 prints \"")
                    || !(w.message.contains("LEFIND") || w.message.contains("SINVRT"))),
            "{case}: {:?}",
            f.warnings
        );
        n += 1;
    }
    assert!(n >= 20, "{n} samples");
}

#[test]
fn exact_warning_and_error_text() {
    let shape = |points: &[[f64; 2]], kind| {
        check_shape(&ShapePoints {
            kind,
            line: 7,
            points,
            x_range: None,
        })
    };
    let w = shape(&[[1.0, 0.0], [0.0, 0.0]], ShapeKind::Airfoil).unwrap();
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].line, 7);
    assert_eq!(
        w[0].message,
        "airfoil: AVL 3.52 prints \"** LEFIND: Leading edge not found.  Continuing...\" and \
         uses the end of the outline's first stretch of falling x as the leading edge"
    );
    let w = shape(&[[0.0, 0.0], [0.0, 1.0], [0.0, 2.0]], ShapeKind::Body).unwrap();
    assert_eq!(w.len(), 2);
    assert_eq!(
        w[1].message,
        "body shape: AVL 3.52 prints \"SINVRT: spline inversion failed.  Continuing...\" 98 \
         times while it samples the camber line"
    );
    let w = shape(
        &[
            [1.0, 0.0],
            [0.5, 0.1],
            [0.9, 0.2],
            [0.1, 0.1],
            [0.0, 0.0],
            [0.5, -0.1],
            [1.0, 0.0],
        ],
        ShapeKind::Airfoil,
    )
    .unwrap();
    assert!(
        w[0].message
            .ends_with("Continuing...\" 1 time while it samples the camber line")
    );
    let e = shape(&[[0.0, 0.0], [0.0, 1.0], [0.0, 2.0]], ShapeKind::Airfoil).unwrap_err();
    assert_eq!((e.line, e.column), (7, 1));
    assert_eq!(
        e.message,
        "airfoil: its camber line is not a number where AVL interpolates it (no usable \
         leading edge); AVL 3.52 hangs on it (AKIMA loops for ever)"
    );
    let e = shape(
        &[[1.0, 0.0], [1.0, 0.0], [0.0, 0.0], [1.0, 0.1]],
        ShapeKind::Body,
    )
    .unwrap_err();
    assert_eq!(
        e.message,
        "body shape: first input point duplicated; AVL 3.52 prints \"SEGSPL:  First input \
         point duplicated\" and stops"
    );
    let e = shape(
        &[[1.0, 0.0], [0.0, 0.0], [1.0, 0.1], [1.0, 0.1]],
        ShapeKind::Airfoil,
    )
    .unwrap_err();
    assert_eq!(
        e.message,
        "airfoil: last input point duplicated; AVL 3.52 prints \"SEGSPL:  Last  input point \
         duplicated\" and stops"
    );
    // A normal airfoil and body: nothing.
    let good = [
        [1.0, 0.0],
        [0.5, 0.06],
        [0.0, 0.0],
        [0.5, -0.06],
        [1.0, 0.0],
    ];
    assert_eq!(shape(&good, ShapeKind::Airfoil).unwrap(), vec![]);
    assert_eq!(shape(&good, ShapeKind::Body).unwrap(), vec![]);
}

#[test]
fn akima_hangs_exactly_where_avls_search_loops() {
    let nan = f64::NAN;
    // A NaN target with a search to do.
    assert!(akima_hangs(&[0.0, 1.0, 2.0], nan));
    // Two points: one step with nstep = 0, which leaves the loop.
    assert!(!akima_hangs(&[0.0, 1.0], nan));
    // Same first and last value: no search.
    assert!(!akima_hangs(&[0.0, 5.0, 0.0], nan));
    // A NaN first or last point: X(1) .NE. X(N), but the search only
    // looks at an end with nstep = 0, which leaves the loop.
    assert!(!akima_hangs(&[nan, 1.0, 2.0, 3.0, 4.0], 0.5));
    assert!(!akima_hangs(&[0.0, 1.0, 2.0, 3.0, nan], 3.5));
    // A NaN the search never visits.
    assert!(!akima_hangs(
        &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, nan, 7.0, 8.0],
        0.5
    ));
    // ... and one it does.
    assert!(akima_hangs(
        &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, nan, 7.0, 8.0],
        7.5
    ));
    // Where it would hang, akima returns NaN instead of looping.
    let y = [0.0; 9];
    let (v, s) = akima(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, nan, 7.0, 8.0], &y, 7.5);
    assert!(v.is_nan() && s.is_nan());
}

proptest! {
    /// Finite, strictly monotone abscissas never hang, whatever the target
    /// (finite), and akima gives a finite value there.
    #[test]
    fn finite_monotone_data_never_hangs(
        steps in proptest::collection::vec(0.01f64..10.0, 1..40),
        start in -100.0f64..100.0,
        descending in any::<bool>(),
        t in -2.0f64..3.0,
    ) {
        let mut x = vec![start];
        for d in &steps {
            x.push(x[x.len() - 1] + d);
        }
        if descending {
            x.reverse();
        }
        let lo = x.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let xx = lo + t * (hi - lo);
        prop_assert!(!akima_hangs(&x, xx));
        let y: Vec<f64> = x.iter().map(|v| v.sin()).collect();
        let (v, s) = akima(&x, &y, xx);
        prop_assert!(v.is_finite() && s.is_finite());
    }

    /// A NaN target hangs exactly when the search takes a step (n > 2 and
    /// the ends differ).
    #[test]
    fn nan_target_hangs_when_there_is_a_search(
        x in proptest::collection::vec(-10.0f64..10.0, 1..20),
    ) {
        let n = x.len();
        let expect = x[0] != x[n - 1] && n > 2;
        prop_assert_eq!(akima_hangs(&x, f64::NAN), expect);
    }
}

/// T232: a body with a flat shape (a straight line, or one whose leading
/// edge AVL can't find) comes out with zero volume, and AVL gives it no
/// forces. VOLAR's length, area and volume equal AVL's `FB` rows (printed to
/// 6 decimals) on every body scenario, and the warning comes exactly on the
/// zero-volume ones, on the line of the last `BFILE` file name.
#[test]
fn zero_volume_bodies_match_avls_body_rows() {
    let log = std::fs::read_to_string(dir().with_file_name("shape-warn-fb.txt")).unwrap();
    let (mut flat, mut crossed) = (0, 0);
    let mut rows = 0;
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let v: Vec<&str> = line.trim_end_matches('\r').split(' ').collect();
        let name = v[0];
        let num = |k: usize| v[k].parse::<f64>().unwrap();
        let (length, area, volume) = (num(2), num(3), num(4));
        let bytes = std::fs::read(dir().join(format!("{name}.avl"))).unwrap();
        let f = load_avl_bytes(&bytes, &dir()).unwrap();
        let shapes = volar_io::avl::read_body_shapes(&f, &dir());
        let layout = volar_geom::input::body_layout(&f, &shapes).unwrap();
        let b = &layout.bodies[0];
        let printed = |x: f64| format!("{x:.6}").replace("-0.000000", "0.000000");
        assert_eq!(printed(b.length), printed(length), "{name}");
        assert_eq!(printed(b.surface_area), printed(area), "{name}");
        assert_eq!(printed(b.volume), printed(volume), "{name}");
        // AVL's forces: all zero exactly when the volume is zero.
        let forces_zero = (5..=10).all(|k| num(k) == 0.0);
        assert_eq!(forces_zero, b.volume == 0.0, "{name}");
        let warned: Vec<&volar_io::Warning> = f
            .warnings
            .iter()
            .filter(|w| w.message.contains("zero volume"))
            .collect();
        if b.volume == 0.0 {
            flat += 1;
            let bfile = f.bodies[0].files.last().unwrap().line;
            assert_eq!(warned.len(), 1, "{name}");
            assert_eq!(warned[0].line, bfile, "{name}");
            assert_eq!(
                warned[0].message,
                format!(
                    "body 'Fuse' has zero volume as AVL builds it (length {}): its shape has no \
                     thickness, so AVL 3.52 gives it no forces",
                    b.length
                )
            );
        } else {
            assert!(warned.is_empty(), "{name}: {warned:?}");
        }
        // T234: a negative area, as AVL prints it, gets its own warning.
        let negative: Vec<&volar_io::Warning> = f
            .warnings
            .iter()
            .filter(|w| w.message.contains("negative surface area"))
            .collect();
        if area < 0.0 {
            crossed += 1;
            assert_eq!(negative.len(), 1, "{name}");
            assert_eq!(negative[0].line, f.bodies[0].files.last().unwrap().line);
            assert_eq!(
                negative[0].message,
                format!(
                    "body 'Fuse' has a negative surface area as AVL builds it ({}): its shape's \
                     two sides cross, so some radii come out negative, and AVL 3.52 uses them",
                    v[3]
                )
            );
        } else {
            assert!(negative.is_empty(), "{name}: {negative:?}");
        }
        rows += 1;
    }
    assert_eq!((rows, flat, crossed), (6, 3, 1));
}

/// No body of a sample has zero volume or a negative area, so no sample
/// gets either warning.
#[test]
fn no_sample_body_is_flat() {
    let runs = sample_path("");
    for case in sample_cases() {
        let bytes = std::fs::read(runs.join(format!("{case}.avl"))).unwrap();
        let f = load_avl_bytes(&bytes, &runs).unwrap();
        assert!(
            !f.warnings.iter().any(|w| w.message.contains("zero volume")
                || w.message.contains("negative surface area")),
            "{case}"
        );
    }
}
