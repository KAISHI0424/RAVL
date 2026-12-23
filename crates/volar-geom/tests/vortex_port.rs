//! T244: the vortices of every sample surface against AVL's own. Probe
//! `vortex_input` runs AVL 3.52's INPUT on the files of probe
//! `strips_input` (all 55 samples, and the `kcmax` (Nchordwise 50, 51, 80),
//! `nspan-surface`, `nspan-sum` and `strips500` scenario files) and prints
//! each surface's first vortex and chordwise count, each printed strip's
//! first vortex and count, and each printed vortex's bound-leg ends and
//! middle, control point, source point, `DXV` and `CHORDV` (a sample of
//! them on large files: see the probe).
//!
//! VOLAR builds each surface's vortices with `surface_vortices` (CSPACER with
//! `Nchordwise` cut to 50, `Cspace` and the strip's `CLAFC` from T243).
//! AVL's surfaces from the file are compared in order; the `YDUPLICATE`
//! images are T252's. Every value must match: bit for bit on Linux (CSPACER
//! uses libm's cos and sin), 1e-10 relative to the surface's size
//! elsewhere; the counts and first-vortex indices exactly.
//!
//! T245 adds the camber slopes `SLOPEC` and `SLOPEV` (the W line), with the
//! 11 `afile` scenario files for sections read from airfoil files.

use volar_geom::section::section_shape;
use volar_geom::strips::{
    image_vortices, surface_camber_slopes, surface_strip_polars, surface_vortices,
};
use volar_io::avl::parse_avl_in;
use volar_testdata::{probe_text, workspace_root};

struct Surf {
    imags: i32,
    jfrst: usize,
    nj: usize,
    ifrst: usize,
    nk: usize,
    name: String,
}

#[derive(Default)]
struct FileRun {
    label: String,
    name: String,
    nvor: usize,
    surfs: Vec<Surf>,
    /// Strip j -> (IJFRST, NVSTRP), if printed.
    strips: std::collections::BTreeMap<usize, (usize, usize)>,
    /// Vortex i -> 15 positions then DXV, CHORDV, SLOPEC, SLOPEV.
    vortices: std::collections::BTreeMap<usize, [f64; 19]>,
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("bad number {s}"))
}

fn runs() -> (usize, Vec<FileRun>) {
    let text = probe_text("vortex_input").unwrap();
    let mut tried = 0;
    let mut out: Vec<FileRun> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"TRY") => tried += 1,
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                out.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    nvor: f[5].parse().unwrap(),
                    ..Default::default()
                });
            }
            Some(&"SURF") => {
                let r = out.last_mut().unwrap();
                let n = |k: usize| f[k].parse::<usize>().unwrap();
                assert_eq!(n(1), r.surfs.len() + 1);
                r.surfs.push(Surf {
                    imags: f[2].parse().unwrap(),
                    jfrst: n(3),
                    nj: n(4),
                    ifrst: n(5),
                    nk: n(6),
                    name: f[7..].join(" "),
                });
            }
            Some(&"S") => {
                let r = out.last_mut().unwrap();
                let n = |k: usize| f[k].parse::<usize>().unwrap();
                assert!(r.strips.insert(n(1), (n(2), n(3))).is_none(), "{line}");
            }
            Some(&"V") => {
                let r = out.last_mut().unwrap();
                let mut v = [0.0; 19];
                for (k, s) in f[2..17].iter().enumerate() {
                    v[k] = num(s);
                }
                assert!(
                    r.vortices.insert(f[1].parse().unwrap(), v).is_none(),
                    "{line}"
                );
            }
            Some(&"W") => {
                let r = out.last_mut().unwrap();
                let v = r.vortices.get_mut(&f[1].parse().unwrap()).unwrap();
                assert_eq!(f.len(), 6, "{line}");
                for k in 0..4 {
                    v[15 + k] = num(f[2 + k]);
                }
            }
            _ => {}
        }
    }
    (tried, out)
}

fn same(a: f64, b: f64, tol: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= tol
    }
}

/// Surfaces from the files that the probe printed (55 samples, the
/// scenario files and the 11 `afile` files).
const SURFACES: usize = 161;

const NAMES: [&str; 17] = [
    "RV1x", "RV1y", "RV1z", "RV2x", "RV2y", "RV2z", "RVx", "RVy", "RVz", "RCx", "RCy", "RCz",
    "RSx", "RSy", "RSz", "DXV", "CHORDV",
];

#[test]
fn every_sample_vortex_matches_avl() {
    let (tried, runs) = runs();
    assert_eq!((tried, runs.len()), (108, 95));
    let (mut compared, mut surfaces, mut strips_seen, mut with_claf) = (0, 0, 0, 0);
    for r in &runs {
        let dir = match r.label.as_str() {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap_or_else(|e| panic!("{}: {e}", r.name));
        // AVL's vortex count: strips times NK, images included.
        assert_eq!(
            r.surfs.iter().map(|s| s.nj * s.nk).sum::<usize>(),
            r.nvor,
            "{}",
            r.name
        );
        let real: Vec<&Surf> = r.surfs.iter().filter(|s| s.imags == 1).collect();
        assert_eq!(real.len(), file.surfaces.len(), "{}", r.name);
        for (avl, s) in real.iter().zip(&file.surfaces) {
            let what = format!("{} surface {}", r.name, s.name);
            assert_eq!(avl.name, s.name.trim_end(), "{what}");
            let got = surface_vortices(s).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            let claf: Vec<f64> = surface_strip_polars(s)
                .unwrap()
                .iter()
                .map(|p| p.claf)
                .collect();
            assert_eq!(got.len(), avl.nj, "{what}");
            assert_eq!(avl.nk, s.n_chord.clamp(0, 50) as usize, "{what}: NK");
            let size = r
                .vortices
                .range(avl.ifrst..avl.ifrst + avl.nj * avl.nk)
                .flat_map(|(_, v)| v[..15].iter())
                .fold(1e-300f64, |m, x| m.max(x.abs()));
            for (k, vs) in got.iter().enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, nvstrp)) = r.strips.get(&j) else {
                    continue;
                };
                strips_seen += 1;
                assert_eq!(nvstrp, vs.len(), "{what}: strip {j} NVSTRP");
                assert_eq!(ijfrst, avl.ifrst + k * avl.nk, "{what}: strip {j} IJFRST");
                for (iv, v) in vs.iter().enumerate() {
                    let Some(w) = r.vortices.get(&(ijfrst + iv)) else {
                        continue;
                    };
                    let g = [
                        v.rv1.x, v.rv1.y, v.rv1.z, v.rv2.x, v.rv2.y, v.rv2.z, v.rv.x, v.rv.y,
                        v.rv.z, v.rc.x, v.rc.y, v.rc.z, v.rs.x, v.rs.y, v.rs.z, v.dxv, v.chordv,
                    ];
                    for (n, (a, b)) in g.iter().zip(&w[..17]).enumerate() {
                        assert!(
                            same(*a, *b, 1e-10 * size),
                            "{what}: strip {j} vortex {} {} {a:e} vs AVL {b:e}",
                            iv + 1,
                            NAMES[n]
                        );
                        compared += 1;
                    }
                    with_claf += usize::from(claf[k] != 1.0);
                }
            }
            surfaces += 1;
        }
    }
    // Every printed vortex of a surface from a file is compared.
    let printed_real: usize = runs
        .iter()
        .map(|r| {
            r.surfs
                .iter()
                .filter(|s| s.imags == 1)
                .map(|s| r.vortices.range(s.ifrst..s.ifrst + s.nj * s.nk).count())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(compared, printed_real * 17);
    assert_eq!(surfaces, SURFACES);
    assert!(strips_seen > 1000, "{strips_seen}");
    // Strips whose CLAFC is not 1 move the control points: they are there.
    assert!(with_claf > 100, "{with_claf}");
}

/// T245: the camber slopes `SLOPEC` and `SLOPEV` at every printed vortex
/// of every surface from a file (NACA, AIRFOIL, AFILE (found, missing,
/// short, unreadable) and flat sections), from `surface_camber_slopes` with
/// the section shapes of `section_shape`.
#[test]
fn every_sample_camber_slope_matches_avl() {
    let (_, runs) = runs();
    let (mut compared, mut nonzero, mut afile) = (0, 0, 0);
    for r in &runs {
        let dir = match r.label.as_str() {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let real: Vec<&Surf> = r.surfs.iter().filter(|s| s.imags == 1).collect();
        for (avl, s) in real.iter().zip(&file.surfaces) {
            let what = format!("{} surface {}", r.name, s.name);
            let shapes: Vec<_> = s
                .sections
                .iter()
                .map(|sec| section_shape(sec, &dir).unwrap_or_else(|e| panic!("{what}: {e:?}")))
                .collect();
            let got = surface_camber_slopes(s, &shapes).unwrap();
            let vort = surface_vortices(s).unwrap();
            assert_eq!(got.len(), avl.nj, "{what}");
            for (k, (sl, vs)) in got.iter().zip(&vort).enumerate() {
                assert_eq!(sl.len(), vs.len(), "{what}: strip {k}");
                let ijfrst = avl.ifrst + k * avl.nk;
                for (iv, g) in sl.iter().enumerate() {
                    let Some(w) = r.vortices.get(&(ijfrst + iv)) else {
                        continue;
                    };
                    for (n, (a, b)) in g.iter().zip(&w[17..]).enumerate() {
                        assert!(
                            same(*a, *b, 1e-10 * (1.0 + b.abs())),
                            "{what}: strip {} vortex {} {} {a:e} vs AVL {b:e}",
                            avl.jfrst + k,
                            iv + 1,
                            ["SLOPEC", "SLOPEV"][n]
                        );
                        compared += 1;
                        nonzero += usize::from(*b != 0.0);
                        afile += usize::from(r.label == "afile");
                    }
                }
            }
        }
    }
    let printed_real: usize = runs
        .iter()
        .map(|r| {
            r.surfs
                .iter()
                .filter(|s| s.imags == 1)
                .map(|s| r.vortices.range(s.ifrst..s.ifrst + s.nj * s.nk).count())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(compared, printed_real * 2);
    assert!(nonzero > 1000, "{nonzero}");
    assert!(afile > 100, "{afile}");
}

/// T252: every `YDUPLICATE` image vortex AVL prints (`IMAGS = -1`, built by
/// SDUPL right after its surface) equals `image_vortices` of VOLAR's
/// vortices of that surface, with the camber slopes copied: bit for bit on
/// Linux, 1e-10 of the surface's size elsewhere. AVL leaves every image
/// source point `RS` at zero.
#[test]
fn every_image_vortex_matches_avl() {
    let (_, runs) = runs();
    let (mut images, mut compared, mut sloped) = (0usize, 0usize, 0usize);
    for r in &runs {
        let dir = match r.label.as_str() {
            "runs" => workspace_root().join("reference/avl-3.52/runs"),
            l => workspace_root().join("tests/data/avl-quirks").join(l),
        };
        let src = std::fs::read_to_string(dir.join(&r.name))
            .unwrap()
            .replace("\r\n", "\n");
        let file = parse_avl_in(&src, &dir).unwrap();
        let mut real = file.surfaces.iter();
        let mut last = None;
        for avl in &r.surfs {
            if avl.imags == 1 {
                let s = real.next().unwrap();
                let shapes: Vec<_> = s
                    .sections
                    .iter()
                    .map(|sec| section_shape(sec, &dir).unwrap())
                    .collect();
                last = Some((
                    surface_vortices(s).unwrap(),
                    surface_camber_slopes(s, &shapes).unwrap(),
                    s.y_duplicate,
                ));
                continue;
            }
            assert_eq!(avl.imags, -1);
            let what = format!("{} image {}", r.name, avl.name);
            let (vort, slopes, ydup) = last.take().expect("an image follows its surface");
            let got = image_vortices(&vort, ydup.expect("the surface has YDUPLICATE"));
            assert_eq!(got.len(), avl.nj, "{what}");
            let size = r
                .vortices
                .range(avl.ifrst..avl.ifrst + avl.nj * avl.nk)
                .flat_map(|(_, v)| v[..15].iter())
                .fold(1e-300f64, |m, x| m.max(x.abs()));
            for (k, (vs, sl)) in got.iter().zip(&slopes).enumerate() {
                let j = avl.jfrst + k;
                if let Some(&(ijfrst, nvstrp)) = r.strips.get(&j) {
                    assert_eq!(nvstrp, vs.len(), "{what}: strip {j}");
                    assert_eq!(ijfrst, avl.ifrst + k * avl.nk, "{what}: strip {j}");
                }
                for (iv, (v, s)) in vs.iter().zip(sl).enumerate() {
                    let Some(w) = r.vortices.get(&(avl.ifrst + k * avl.nk + iv)) else {
                        continue;
                    };
                    assert_eq!(&w[12..15], &[0.0; 3], "{what}: AVL's image RS");
                    let g = [
                        v.rv1.x, v.rv1.y, v.rv1.z, v.rv2.x, v.rv2.y, v.rv2.z, v.rv.x, v.rv.y,
                        v.rv.z, v.rc.x, v.rc.y, v.rc.z, v.rs.x, v.rs.y, v.rs.z, v.dxv, v.chordv,
                        s[0], s[1],
                    ];
                    for (n, (a, b)) in g.iter().zip(w).enumerate() {
                        let tol = if n < 17 {
                            1e-10 * size
                        } else {
                            1e-10 * (1.0 + b.abs())
                        };
                        assert!(
                            same(*a, *b, tol),
                            "{what}: strip {j} vortex {} {} {a:e} vs AVL {b:e}",
                            iv + 1,
                            [&NAMES[..], &["SLOPEC", "SLOPEV"]].concat()[n]
                        );
                        compared += 1;
                    }
                    sloped += usize::from(s[0] != 0.0);
                }
            }
            images += 1;
        }
    }
    let printed: usize = runs
        .iter()
        .map(|r| {
            r.surfs
                .iter()
                .filter(|s| s.imags == -1)
                .map(|s| r.vortices.range(s.ifrst..s.ifrst + s.nj * s.nk).count())
                .sum::<usize>()
        })
        .sum();
    assert_eq!(compared, printed * 19);
    assert!(images > 40, "{images}");
    assert!(printed > 800, "{printed}");
    assert!(sloped > 300, "{sloped}");
}

mod props {
    use proptest::prelude::*;
    use volar_geom::Vec3;
    use volar_geom::strips::{Strip, image_vortices, strip_vortices};

    fn strip(le1: Vec3, le2: Vec3, le: Vec3, c: (f64, f64, f64)) -> Strip {
        Strip {
            le1,
            le2,
            le,
            chord1: c.0,
            chord2: c.1,
            chord: c.2,
            width: 1.0,
            tan_le: 0.0,
            tan_te: 0.0,
            ainc1: 0.0,
            ainc2: 0.0,
            ainc: 0.0,
            section: 0,
            frac: 0.5,
        }
    }

    fn v3() -> impl Strategy<Value = Vec3> {
        (-20.0f64..20.0, -20.0f64..20.0, -20.0f64..20.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
    }

    proptest! {
        /// `Nchordwise` cut to 0..=50 elements; every point keeps its
        /// edge's y and z exactly and lies within its chord (control points
        /// only aft of the leading edge); the elements
        /// tile the chord (their DXV add up to it) and all carry it.
        #[test]
        fn elements_tile_the_chord(
            le1 in v3(), le2 in v3(), le in v3(),
            c1 in 0.01f64..5.0, c2 in 0.01f64..5.0, c in 0.01f64..5.0,
            n in -3i32..70, cspace in -3.0f64..3.0, claf in 0.01f64..1.99,
        ) {
            let s = strip(le1, le2, le, (c1, c2, c));
            let v = strip_vortices(&s, n, cspace, claf);
            prop_assert_eq!(v.len(), n.clamp(0, 50) as usize);
            let tol = 1e-12 * (1.0 + le.x.abs() + c);
            let within = |p: Vec3, e: Vec3, ch: f64| {
                p.y == e.y && p.z == e.z && p.x >= e.x - tol && p.x <= e.x + ch + tol
            };
            for e in &v {
                prop_assert!(within(e.rv1, le1, c1));
                prop_assert!(within(e.rv2, le2, c2));
                prop_assert!(within(e.rv, le, c));
                // CLAF over 1 can move a control point past the trailing
                // edge (one element: 1/4 + CLAF/2 of the chord), as in AVL.
                prop_assert!(e.rc.y == le.y && e.rc.z == le.z && e.rc.x >= le.x - tol);
                prop_assert!(within(e.rs, le, c));
                prop_assert!(e.dxv >= 0.0);
                prop_assert_eq!(e.chordv, c);
            }
            if !v.is_empty() {
                let sum: f64 = v.iter().map(|e| e.dxv).sum();
                prop_assert!((sum - c).abs() <= 1e-12 * c, "{} vs {}", sum, c);
            }
        }

        /// Imaging twice in the same plane gives the vortices back (y to
        /// rounding), except
        /// the source points, which AVL's image never sets; an image keeps
        /// the element lengths and chords and puts every point at the
        /// mirrored y.
        #[test]
        fn imaging_twice_is_identity(
            le1 in v3(), le2 in v3(), le in v3(),
            c in 0.01f64..5.0, n in 1i32..20, ydup in -10i32..10,
        ) {
            let ydup = f64::from(ydup) / 4.0;
            let s = strip(le1, le2, le, (c, c, c));
            let v = vec![strip_vortices(&s, n, 1.0, 1.0)];
            let once = image_vortices(&v, ydup);
            let twice = image_vortices(&once, ydup);
            for ((a, b), o) in v[0].iter().zip(&twice[0]).zip(&once[0]) {
                // x and z exactly; y up to the rounding of -(-y + 2d) + 2d.
                for (p, q) in [(a.rv1, b.rv1), (a.rv2, b.rv2), (a.rv, b.rv), (a.rc, b.rc)] {
                    prop_assert_eq!((p.x, p.z), (q.x, q.z));
                    let tol = 4.0 * f64::EPSILON * (p.y.abs() + 4.0 * ydup.abs());
                    prop_assert!((p.y - q.y).abs() <= tol, "{} vs {}", p.y, q.y);
                }
                prop_assert_eq!((a.dxv, a.chordv), (o.dxv, o.chordv));
                prop_assert_eq!(o.rs, volar_geom::Vec3::ZERO);
                prop_assert_eq!(o.rv1.y, 2.0 * ydup - a.rv2.y);
                prop_assert_eq!((o.rv1.x, o.rv1.z), (a.rv2.x, a.rv2.z));
            }
        }
    }
}
