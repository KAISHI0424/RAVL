//! T243: each strip's lift-slope factor (`CLAFC`) and CD(CL) polar
//! (`CLCD(1:6)`, `LVISCSTRP`) against AVL's own. Probe `strip_polar`:
//!
//! - runs MAKESURF's `CHORD` and `CLAFC` lines, copied, on a grid of 2250
//!   inputs built from integers (`CLAFC` is local to MAKESURF; its effect,
//!   the control points CSPACER places, is checked with the vortices);
//! - runs AVL 3.52's INPUT on all 55 sample files and the `cdcl` scenario
//!   files c01-c06 (polars on surfaces and sections, ties, extremes, a
//!   section without a polar after one with) and prints every strip's
//!   `CLCD` and `LVISCSTRP`, `YDUPLICATE` images included.
//!
//! VOLAR parses each file and builds each surface's strip polars with
//! `surface_strip_polars`. The blends are a few products and sums, so on
//! given inputs they match AVL bit for bit on every system (the probe
//! grid). Through whole files every value matches bit for bit on Linux;
//! elsewhere the strip fractions come from SPACER's cosines, whose libm
//! may differ by an ulp, so values agree to 1e-12 relative there (Kaishi
//! approved this on 2026-12-06, as in strips_port). Each
//! `YDUPLICATE` image carries its surface's polars unchanged, as SDUPL
//! copies them.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::placement::{PlacedInterval, PlacedSection};
use volar_geom::strips::{Strip, section_clcd, strip_polar, surface_strip_polars};
use volar_io::avl::parse_avl_in;
use volar_testdata::{probe_text, workspace_root};

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("bad number {s}"))
}

struct Surf {
    imags: i32,
    jfrst: usize,
    nj: usize,
    name: String,
}

struct FileRun {
    label: String,
    name: String,
    surfs: Vec<Surf>,
    /// Strip j - 1 -> (LVISCSTRP, CLCD(1:6)).
    strips: Vec<(bool, [f64; 6])>,
}

fn probe() -> (Vec<[f64; 7]>, Vec<String>, Vec<FileRun>) {
    let text = probe_text("strip_polar").unwrap();
    let (mut grid, mut tried, mut runs) = (Vec::new(), Vec::new(), Vec::<FileRun>::new());
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"C") => grid.push(std::array::from_fn(|k| num(f[k + 1]))),
            Some(&"TRY") => tried.push(f[1].to_string()),
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                assert_eq!(tried.last().map(String::as_str), Some(f[1]), "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                runs.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    surfs: Vec::new(),
                    strips: Vec::with_capacity(f[4].parse().unwrap()),
                });
            }
            Some(&"SURF") => {
                let r = runs.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), r.surfs.len() + 1);
                r.surfs.push(Surf {
                    imags: f[2].parse().unwrap(),
                    jfrst: f[3].parse().unwrap(),
                    nj: f[4].parse().unwrap(),
                    name: f[5..].join(" "),
                });
            }
            Some(&"P") => {
                let r = runs.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), r.strips.len() + 1);
                let v = match f[2] {
                    "0" => false,
                    "1" => true,
                    x => panic!("bad flag {x}"),
                };
                r.strips.push((v, std::array::from_fn(|k| num(f[k + 3]))));
            }
            _ => {}
        }
    }
    (grid, tried, runs)
}

fn bits_eq(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}

/// Bit for bit on Linux (glibc cos, as AVL's build); 1e-12 relative
/// elsewhere, where the strip fractions' cosines may differ by an ulp.
fn file_eq(a: f64, b: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        bits_eq(a, b)
    } else {
        a.is_nan() && b.is_nan() || (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
    }
}

fn end(chord: f64) -> PlacedSection {
    PlacedSection {
        le: Vec3::new(0.0, 0.0, 0.0),
        chord,
        ainc: 0.0,
        chsin: 0.0,
        chcos: chord,
    }
}

fn strip(chord: f64, frac: f64) -> Strip {
    let o = Vec3::new(0.0, 0.0, 0.0);
    Strip {
        le1: o,
        le2: o,
        le: o,
        chord1: 0.0,
        chord2: 0.0,
        chord,
        width: 0.0,
        tan_le: 0.0,
        tan_te: 0.0,
        ainc1: 0.0,
        ainc2: 0.0,
        ainc: 0.0,
        section: 0,
        frac,
    }
}

#[test]
fn claf_blend_matches_avl_lines() {
    let (grid, _, _) = probe();
    assert_eq!(grid.len(), 2250);
    let zero = [0.0; 6];
    for [fc, cl, cr, al, ar, chordc, clafc] in grid {
        // The chord at the control point, as interval_strips blends it.
        assert!(bits_eq((1.0 - fc) * cl + fc * cr, chordc));
        let iv = PlacedInterval {
            left: end(cl),
            right: end(cr),
            width: 1.0,
        };
        let p = strip_polar(&iv, &strip(chordc, fc), (al, ar), (&zero, &zero));
        assert!(
            bits_eq(p.claf, clafc),
            "FC {fc} chords {cl} {cr} CLAF {al} {ar}: {:e} vs AVL {clafc:e}",
            p.claf
        );
        assert!(!p.viscous);
    }
}

#[test]
fn every_strip_polar_matches_avl() {
    let (_, tried, runs) = probe();
    assert_eq!((tried.len(), runs.len()), (61, 61));
    let (mut compared, mut viscous, mut surfaces, mut images) = (0, 0, 0, 0);
    for r in &runs {
        let dir = match r.label.as_str() {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap_or_else(|e| panic!("{}: {e}", r.name));
        assert_eq!(
            r.surfs.iter().filter(|s| s.imags == 1).count(),
            file.surfaces.len(),
            "{}",
            r.name
        );
        let mut real = file.surfaces.iter();
        let mut last: Vec<(bool, [f64; 6])> = Vec::new();
        for avl in &r.surfs {
            let want = &r.strips[avl.jfrst - 1..avl.jfrst - 1 + avl.nj];
            if avl.imags == -1 {
                // SDUPL copies CLCD and LVISCSTRP strip by strip.
                assert_eq!(want.len(), last.len(), "{} image {}", r.name, avl.name);
                for (w, g) in want.iter().zip(&last) {
                    assert!(w.0 == g.0 && w.1.iter().zip(&g.1).all(|(a, b)| file_eq(*a, *b)));
                }
                images += 1;
                continue;
            }
            let s = real.next().unwrap();
            let what = format!("{} surface {}", r.name, s.name);
            assert_eq!(avl.name, s.name.trim_end(), "{what}");
            let got = surface_strip_polars(s).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert_eq!(got.len(), avl.nj, "{what}");
            last.clear();
            for (j, (g, w)) in got.iter().zip(want).enumerate() {
                assert_eq!(g.viscous, w.0, "{what}: strip {} LVISCSTRP", j + 1);
                for (k, (a, b)) in g.clcd.iter().zip(&w.1).enumerate() {
                    assert!(
                        file_eq(*a, *b),
                        "{what}: strip {} CLCD({}) {a:e} vs AVL {b:e}",
                        j + 1,
                        k + 1
                    );
                    compared += 1;
                }
                viscous += usize::from(g.viscous);
                last.push((g.viscous, g.clcd));
            }
            surfaces += 1;
        }
    }
    let all: usize = runs.iter().map(|r| r.strips.len()).sum();
    let image_strips: usize = runs
        .iter()
        .flat_map(|r| r.surfs.iter().filter(|s| s.imags == -1).map(|s| s.nj))
        .sum();
    assert_eq!(compared, (all - image_strips) * 6);
    assert_eq!((surfaces, images), (142, 82));
    // Polars do reach the strips: not every strip is flagged inviscid.
    assert!(viscous > 300, "{viscous}");
}

/// `section_clcd` stores a polar in AVL's order and zeros without one; a
/// section's own polar wins over the surface's.
#[test]
fn section_polar_order_and_fallback() {
    let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1.0 4 1.0\nCDCL\n\
               0.5 0.01 -0.4 0.02 1.2 0.03\n\
               SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\nCDCL\n1 0.04 0 0.05 -1 0.06\n";
    let f = parse_avl_in(src, std::path::Path::new(".")).unwrap();
    let s = &f.surfaces[0];
    assert_eq!(
        section_clcd(&s.sections[0], s),
        [-0.4, 0.02, 0.5, 0.01, 1.2, 0.03]
    );
    assert_eq!(
        section_clcd(&s.sections[1], s),
        [-1.0, 0.06, 0.0, 0.05, 1.0, 0.04]
    );
    let mut bare = s.clone();
    bare.cdcl = None;
    bare.sections[1].cdcl = None;
    assert_eq!(section_clcd(&bare.sections[0], &bare), [0.0; 6]);
}

/// `LVISCSTRP` follows the blended CDmin (`CLCD(4)`) alone: a polar whose
/// CDmin is 0 leaves the strip inviscid whatever its other drags, and one
/// with a CDmin is viscous even with zero drag at both CL ends.
#[test]
fn viscous_flag_follows_cdmin_only() {
    let iv = PlacedInterval {
        left: end(1.0),
        right: end(1.0),
        width: 1.0,
    };
    let no_min = [-1.0, 0.02, 0.0, 0.0, 1.0, 0.02];
    let only_min = [-1.0, 0.0, 0.5, 0.01, 1.0, 0.0];
    for fc in [0.0, 0.25, 1.0] {
        let p = strip_polar(&iv, &strip(1.0, fc), (1.0, 1.0), (&no_min, &no_min));
        assert!(!p.viscous);
        let p = strip_polar(&iv, &strip(1.0, fc), (1.0, 1.0), (&only_min, &only_min));
        assert!(p.viscous);
    }
    // Blending a polar with none: viscous except at the bare end.
    let zero = [0.0; 6];
    assert!(strip_polar(&iv, &strip(1.0, 0.5), (1.0, 1.0), (&only_min, &zero)).viscous);
    assert!(!strip_polar(&iv, &strip(1.0, 1.0), (1.0, 1.0), (&only_min, &zero)).viscous);
}

proptest! {
    /// The polar is a convex blend of the two sections' (within rounding),
    /// equal to the left one at FC = 0, and the strip is viscous exactly
    /// when its CDmin is not 0; swapping the two ends and using 1 - FC gives
    /// the same CLAFC and polar within rounding.
    #[test]
    fn blend_is_convex_and_symmetric(
        // fc = k / 2^20, so that the swapped run's 1 - fc is exact (an
        // inexact 1 - fc for tiny fc broke the symmetry check off Linux;
        // approved by Kaishi on 2026-12-06).
        fc in (0u32..=1 << 20).prop_map(|k| f64::from(k) / f64::from(1u32 << 20)),
        cl in 0.01f64..10.0,
        cr in 0.0f64..10.0,
        al in 0.01f64..1.99,
        ar in 0.01f64..1.99,
        pl in prop::array::uniform6(prop_oneof![Just(0.0), -2.0f64..2.0]),
        pr in prop::array::uniform6(prop_oneof![Just(0.0), -2.0f64..2.0]),
    ) {
        let chord = (1.0 - fc) * cl + fc * cr;
        let iv = PlacedInterval { left: end(cl), right: end(cr), width: 1.0 };
        let p = strip_polar(&iv, &strip(chord, fc), (al, ar), (&pl, &pr));
        let eps = 8.0 * f64::EPSILON;
        for l in 0..6 {
            let (lo, hi) = (pl[l].min(pr[l]), pl[l].max(pr[l]));
            let m = pl[l].abs().max(pr[l].abs());
            prop_assert!(p.clcd[l] >= lo - eps * m && p.clcd[l] <= hi + eps * m);
        }
        prop_assert_eq!(p.viscous, p.clcd[3] != 0.0);
        let at0 = strip_polar(&iv, &strip(cl, 0.0), (al, ar), (&pl, &pr));
        prop_assert_eq!(at0.clcd, pl);
        prop_assert!((at0.claf - al).abs() <= eps * al);
        // CLAFC = chord-weighted blend: between the two factors.
        prop_assert!(p.claf >= al.min(ar) * (1.0 - eps) && p.claf <= al.max(ar) * (1.0 + eps));
        let rev = PlacedInterval { left: end(cr), right: end(cl), width: 1.0 };
        let q = strip_polar(&rev, &strip(chord, 1.0 - fc), (ar, al), (&pr, &pl));
        prop_assert!((q.claf - p.claf).abs() <= 4.0 * eps * p.claf);
        for l in 0..6 {
            let m = pl[l].abs().max(pr[l].abs());
            prop_assert!((q.clcd[l] - p.clcd[l]).abs() <= 4.0 * eps * m);
        }
    }
}
