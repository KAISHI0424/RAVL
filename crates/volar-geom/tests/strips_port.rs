//! T221: the strips of every sample surface against AVL's own. Probe
//! `strips_input` runs AVL 3.52's INPUT (which runs MAKESURF and SDUPL) on
//! all 55 sample files, on the 15 `sym-images` files (T272: `YDUPLICATE`
//! planes off y = 0, with symmetry planes) and on 42 spanwise-spacing
//! scenario files (`kcmax`,
//! `nspan-surface`, `nspan-sum`, `strips500`: 500-strip surfaces, the 500
//! cap, Nspan 0 intervals, too-small and negative surface Nspanwise) and
//! prints every strip's leading edges, chords, width, sweep slopes and
//! incidences (for a file with over 300 strips, the first and last 5 and
//! every 7th).
//!
//! With exactly 500 strips on a surface AVL writes its last edge into
//! `YPT(501)`, which is `YCP(1)` in memory: the first strip's control point
//! sits at the tip, and with interior sections the fudged nodes follow from
//! it. VOLAR copies that (`strips500` scenarios). The
//! files AVL stops on must be the files VOLAR refuses (`load_avl_bytes`). VOLAR parses each file and builds each
//! surface's strips with `surface_strips`; AVL's surfaces from the file
//! (`IMAGS = 1`) are compared in order, strip by strip, with the
//! `YDUPLICATE` images (`IMAGS = -1`, T040) left out.
//!
//! Every value must match: bit for bit on Linux (the incidences come from
//! libm's sin, cos and atan2), 1e-10 relative to the surface's size
//! elsewhere for positions, chords and widths, and 1e-12 for angles and
//! slopes.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::placement::{PlacedInterval, PlacedSection};
use volar_geom::span::SpanNodes;
use volar_geom::strips::{Strip, image_strips, interval_strips, surface_strips};
use volar_io::avl::parse_avl_in;
use volar_testdata::{probe_text, workspace_root};

struct Surf {
    imags: i32,
    jfrst: usize,
    nj: usize,
    name: String,
}

struct FileRun {
    label: String,
    name: String,
    nstrip: usize,
    surfs: Vec<Surf>,
    /// Strip j - 1 -> [RLE1, RLE2, RLE (9)], then 9 scalars, if printed.
    strips: Vec<Option<[f64; 18]>>,
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("bad number {s}"))
}

/// The files the probe tried (label/name), and the runs of those AVL loaded.
fn runs() -> (Vec<String>, Vec<FileRun>) {
    let text = probe_text("strips_input").unwrap();
    let mut tried = Vec::new();
    let mut out: Vec<FileRun> = Vec::new();
    let mut last_j = 0;
    // After INPUT returns an error (ERROR = 1, AVL's "Read error" without a
    // STOP: a body duplicated on its own plane), the probe still prints the
    // arrays; that file counts as not loaded, so skip to the next TRY.
    let mut skipping = false;
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if skipping && f.first() != Some(&"TRY") {
            continue;
        }
        match f.first() {
            Some(&"TRY") => {
                skipping = false;
                tried.push(f[1].to_string());
            }
            Some(&"FILE") if f[2] == "1" => {
                assert_eq!(tried.last().map(String::as_str), Some(f[1]), "{line}");
                skipping = true;
            }
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                assert_eq!(tried.last().map(String::as_str), Some(f[1]), "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                let nstrip = f[4].parse().unwrap();
                out.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    nstrip,
                    surfs: Vec::new(),
                    strips: vec![None; nstrip],
                });
            }
            Some(&"SURF") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), r.surfs.len() + 1);
                r.surfs.push(Surf {
                    imags: f[2].parse().unwrap(),
                    jfrst: f[3].parse().unwrap(),
                    nj: f[4].parse().unwrap(),
                    name: f[5..].join(" "),
                });
            }
            Some(&"J") => {
                let r = out.last_mut().unwrap();
                let j: usize = f[1].parse().unwrap();
                let mut v = [0.0; 18];
                for (k, s) in f[2..11].iter().enumerate() {
                    v[k] = num(s);
                }
                assert!(r.strips[j - 1].replace(v).is_none(), "{line}");
                last_j = j;
            }
            Some(&"K") => {
                let r = out.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), last_j);
                let v = r.strips[last_j - 1].as_mut().unwrap();
                for (k, s) in f[2..11].iter().enumerate() {
                    v[9 + k] = num(s);
                }
            }
            _ => {}
        }
    }
    (tried, out)
}

fn dir_of(label: &str) -> std::path::PathBuf {
    match label {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        l => workspace_root().join("tests/data/avl-quirks").join(l),
    }
}

fn values(s: &Strip) -> [f64; 18] {
    [
        s.le1.x, s.le1.y, s.le1.z, s.le2.x, s.le2.y, s.le2.z, s.le.x, s.le.y, s.le.z, s.chord1,
        s.chord2, s.chord, s.width, s.tan_le, s.tan_te, s.ainc1, s.ainc2, s.ainc,
    ]
}

const NAMES: [&str; 18] = [
    "RLE1x", "RLE1y", "RLE1z", "RLE2x", "RLE2y", "RLE2z", "RLEx", "RLEy", "RLEz", "CHORD1",
    "CHORD2", "CHORD", "WSTRIP", "TANLE", "TANTE", "AINC1", "AINC2", "AINC",
];

fn same(a: f64, b: f64, tol: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= tol
    }
}

#[test]
fn every_sample_strip_matches_avl() {
    let (tried, runs) = runs();
    assert_eq!((tried.len(), runs.len()), (112, 98));
    // AVL stops on 13 scenario files and returns an error on 1; VOLAR
    // refuses exactly those.
    for t in &tried {
        let (label, name) = t.split_once('/').unwrap();
        let dir = dir_of(label);
        let loaded = load_avl_bytes(&std::fs::read(dir.join(name)).unwrap(), &dir).is_ok();
        let avl_loaded = runs.iter().any(|r| r.label == label && r.name == name);
        assert_eq!(loaded, avl_loaded, "{t}");
    }
    let (mut compared, mut surfaces, mut images, mut printed) = (0usize, 0usize, 0usize, 0usize);
    for r in &runs {
        let dir = dir_of(&r.label);
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap_or_else(|e| panic!("{}: {e}", r.name));
        // Every strip of a file with up to 300 strips is printed.
        let shown = r.strips.iter().filter(|s| s.is_some()).count();
        if r.nstrip <= 300 {
            assert_eq!(shown, r.nstrip, "{}", r.name);
        } else {
            assert_eq!(
                shown,
                10 + (6..=r.nstrip - 5).filter(|j| j % 7 == 0).count(),
                "{}",
                r.name
            );
        }
        let real: Vec<&Surf> = r.surfs.iter().filter(|s| s.imags == 1).collect();
        images += r.surfs.len() - real.len();
        assert_eq!(real.len(), file.surfaces.len(), "{}", r.name);
        for (avl, s) in real.iter().zip(&file.surfaces) {
            let what = format!("{} surface {}", r.name, s.name);
            assert_eq!(avl.name, s.name.trim_end(), "{what}");
            let got = surface_strips(s).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert_eq!(got.len(), avl.nj, "{what}");
            let want = &r.strips[avl.jfrst - 1..avl.jfrst - 1 + avl.nj];
            let size = want
                .iter()
                .flatten()
                .flat_map(|v| v[..13].iter())
                .filter(|x| x.is_finite())
                .fold(1e-300f64, |m, x| m.max(x.abs()));
            for (j, (g, w)) in got.iter().zip(want).enumerate() {
                let Some(w) = w else { continue };
                printed += 1;
                for (k, (a, b)) in values(g).iter().zip(w).enumerate() {
                    let tol = if k < 13 {
                        1e-10 * size
                    } else {
                        1e-12 * (1.0 + b.abs())
                    };
                    assert!(
                        same(*a, *b, tol),
                        "{what}: strip {} {} {a:e} vs AVL {b:e}",
                        j + 1,
                        NAMES[k]
                    );
                    compared += 1;
                }
            }
            surfaces += 1;
        }
    }
    // Every printed strip AVL builds for a surface from a file is compared;
    // the rest are YDUPLICATE images.
    let image_strips: usize = runs
        .iter()
        .flat_map(|r| {
            r.surfs.iter().filter(|s| s.imags == -1).map(|s| {
                r.strips[s.jfrst - 1..s.jfrst - 1 + s.nj]
                    .iter()
                    .flatten()
                    .count()
            })
        })
        .sum();
    let all: usize = runs.iter().map(|r| r.strips.iter().flatten().count()).sum();
    assert_eq!(compared, (all - image_strips) * 18);
    assert_eq!(compared, printed * 18);
    assert_eq!(surfaces, 165);
    assert_eq!(images, 95);
}

/// AVL's strip and vortex counts on the `strips500` files (its log,
/// `strips500.txt`) equal VOLAR's: strips of every surface and its
/// `YDUPLICATE` image, vortices = strips times `Nchordwise`. `ydup_500`
/// stops AVL (its image would go past the 500-strip arrays: SDUPL's
/// "Strip array overflow"), and `two_surfaces_500` gets 1000 strips that
/// AVL's MAKESURF writes past its arrays without a check; `volar check`
/// refuses the first and warns about the second (T241, `nsmax.rs`).
#[test]
fn strips500_counts_match_avl_log() {
    let dir = workspace_root().join("tests/data/avl-quirks/strips500");
    let log = std::fs::read_to_string(dir.with_extension("txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut checked = 0;
    for l in log.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f[1] != "strips" && f[1] != "vortices" {
            continue;
        }
        let want: usize = f[2].parse().unwrap();
        let src = std::fs::read_to_string(dir.join(format!("{}.avl", f[0]))).unwrap();
        let file = parse_avl_in(&src, &dir).unwrap();
        let got: usize = file
            .surfaces
            .iter()
            .map(|s| {
                let n = surface_strips(s).unwrap().len();
                let n = if s.y_duplicate.is_some() { 2 * n } else { n };
                if f[1] == "strips" {
                    n
                } else {
                    n * s.n_chord as usize
                }
            })
            .sum();
        assert_eq!(got, want, "{l}");
        checked += 1;
    }
    assert_eq!(checked, 24);
    assert!(log.contains("ydup_500 say SDUPL: Strip array overflow."));
    assert!(log.contains("two_surfaces_500 strips 1000"));
}

fn end(x: f64, y: f64, z: f64, chord: f64, ainc: f64) -> PlacedSection {
    PlacedSection {
        le: Vec3::new(x, y, z),
        chord,
        ainc,
        chsin: chord * ainc.sin(),
        chcos: chord * ainc.cos(),
    }
}

/// An interval of zero span that still gets strips (two sections at the
/// same y-z point, with their own `Nspan`) gives NaN fractions, so NaN
/// positions, chords and widths, as in AVL; its sweep slopes divide by a
/// zero width.
#[test]
fn zero_span_interval_gives_nan() {
    let iv = PlacedInterval {
        left: end(0.0, 1.0, 0.0, 1.0, 0.0),
        right: end(0.5, 1.0, 0.0, 0.25, 0.1),
        width: 0.0,
    };
    let nodes = SpanNodes {
        edges: vec![1.0, 1.0, 1.0],
        control_points: vec![1.0, 1.0],
        section_edge: vec![0, 2],
    };
    let s = interval_strips(&iv, &nodes, 0);
    assert_eq!(s.len(), 2);
    for st in &s {
        assert!(st.le1.x.is_nan() && st.chord.is_nan() && st.width.is_nan() && st.ainc.is_nan());
        assert_eq!(st.tan_le, f64::INFINITY);
        assert_eq!(st.tan_te, f64::NEG_INFINITY);
    }
}

/// An interval with no strips (both sections on the same edge) gives none.
#[test]
fn empty_interval_gives_no_strips() {
    let iv = PlacedInterval {
        left: end(0.0, 0.0, 0.0, 1.0, 0.0),
        right: end(0.0, 2.0, 0.0, 1.0, 0.0),
        width: 2.0,
    };
    let nodes = SpanNodes {
        edges: vec![0.0, 1.0],
        control_points: vec![0.5],
        section_edge: vec![1, 1],
    };
    assert!(interval_strips(&iv, &nodes, 0).is_empty());
}

/// T251: every `YDUPLICATE` image strip AVL prints (`IMAGS = -1`, built by
/// SDUPL right after its surface) equals `image_strips` of VOLAR's strips of
/// that surface, with the plane's `y` as written: bit for bit on Linux,
/// 1e-10 of the surface's size (positions, chords, widths) and 1e-12
/// (angles, slopes) elsewhere. AVL leaves every image `TANTE` at 0.
#[test]
fn every_image_strip_matches_avl() {
    let (_, runs) = runs();
    let (mut images, mut compared, mut swept) = (0usize, 0usize, 0usize);
    for r in &runs {
        let dir = dir_of(&r.label);
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let mut real = file.surfaces.iter();
        let mut last: Option<(Vec<Strip>, Option<f64>)> = None;
        for avl in &r.surfs {
            if avl.imags == 1 {
                let s = real.next().unwrap();
                last = Some((surface_strips(s).unwrap(), s.y_duplicate));
                continue;
            }
            let what = format!("{} image {}", r.name, avl.name);
            let (strips, ydup) = last.take().expect("an image follows its surface");
            let got = image_strips(&strips, ydup.expect("the surface has YDUPLICATE"));
            assert_eq!(got.len(), avl.nj, "{what}");
            let want = &r.strips[avl.jfrst - 1..avl.jfrst - 1 + avl.nj];
            let size = want
                .iter()
                .flatten()
                .flat_map(|v| v[..13].iter())
                .filter(|x| x.is_finite())
                .fold(1e-300f64, |m, x| m.max(x.abs()));
            for (j, (g, w)) in got.iter().zip(want).enumerate() {
                let Some(w) = w else { continue };
                assert_eq!(w[14], 0.0, "{what}: AVL's image TANTE");
                swept += usize::from(strips[j].tan_te != 0.0);
                for (k, (a, b)) in values(g).iter().zip(w).enumerate() {
                    let tol = if k < 13 {
                        1e-10 * size
                    } else {
                        1e-12 * (1.0 + b.abs())
                    };
                    assert!(
                        same(*a, *b, tol),
                        "{what}: strip {} {} {a:e} vs AVL {b:e}",
                        j + 1,
                        NAMES[k]
                    );
                    compared += 1;
                }
            }
            images += 1;
        }
    }
    let printed: usize = runs
        .iter()
        .flat_map(|r| {
            r.surfs.iter().filter(|s| s.imags == -1).map(|s| {
                r.strips[s.jfrst - 1..s.jfrst - 1 + s.nj]
                    .iter()
                    .flatten()
                    .count()
            })
        })
        .sum();
    assert_eq!(images, 95);
    assert_eq!(compared, printed * 18);
    // Image strips whose own strip has a swept trailing edge: their TANTE
    // really is dropped, not just zero already.
    assert!(swept > 100, "{swept}");
}

fn any_strip() -> impl Strategy<Value = Strip> {
    let v = || {
        (-50.0f64..50.0, -50.0f64..50.0, -50.0f64..50.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    };
    (
        (v(), v(), v()),
        (0.0f64..5.0, 0.0f64..5.0, 0.0f64..5.0, 0.0f64..5.0),
        (-3.0f64..3.0, -3.0f64..3.0),
        (-1.0f64..1.0, -1.0f64..1.0, -1.0f64..1.0),
        (0usize..10, 0.0f64..=1.0),
    )
        .prop_map(
            |((le1, le2, le), (c1, c2, c, w), (tl, tt), (a1, a2, a), (sec, fc))| Strip {
                le1,
                le2,
                le,
                chord1: c1,
                chord2: c2,
                chord: c,
                width: w,
                tan_le: tl,
                tan_te: tt,
                ainc1: a1,
                ainc2: a2,
                ainc: a,
                section: sec,
                frac: fc,
            },
        )
}

proptest! {
    /// Imaging twice in the same plane gives the strips back (positions
    /// within rounding of the mirror arithmetic, everything else exactly),
    /// except `tan_te`, which AVL's images leave at 0; mirrored points are
    /// at the same distance from the plane on the other side.
    #[test]
    fn imaging_twice_gives_the_strips_back(
        strips in prop::collection::vec(any_strip(), 0..6),
        ydup in -10.0f64..10.0,
    ) {
        let once = image_strips(&strips, ydup);
        let twice = image_strips(&once, ydup);
        prop_assert_eq!(twice.len(), strips.len());
        let tol = |p: f64| 4.0 * f64::EPSILON * (p.abs() + 2.0 * ydup.abs());
        for ((s, i), t) in strips.iter().zip(&once).zip(&twice) {
            for (a, b) in [(t.le1, s.le1), (t.le2, s.le2), (t.le, s.le)] {
                prop_assert_eq!((a.x, a.z), (b.x, b.z));
                prop_assert!((a.y - b.y).abs() <= tol(b.y));
            }
            prop_assert!(((i.le.y - ydup) + (s.le.y - ydup)).abs() <= tol(s.le.y));
            prop_assert_eq!(i.le1.x, s.le2.x);
            prop_assert_eq!(
                (t.chord1, t.chord2, t.chord, t.width, t.tan_le, t.tan_te),
                (s.chord1, s.chord2, s.chord, s.width, s.tan_le, 0.0)
            );
            prop_assert_eq!((t.ainc1, t.ainc2, t.ainc), (s.ainc1, s.ainc2, s.ainc));
            prop_assert_eq!((i.ainc1, i.ainc2), (s.ainc2, s.ainc1));
            prop_assert_eq!((t.section, t.frac), (s.section, s.frac));
        }
    }
}
