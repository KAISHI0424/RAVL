//! T037: SCALE, TRANSLATE and ANGLE applied to a surface's sections, as
//! AVL's MAKESURF places each section interval (amake.f lines 273-298).
//! Probe `section_place` runs AVL's own lines (copied verbatim, checked by
//! `probe_copies`) on 600 generated intervals: scales 0, 1, negative, tiny
//! and large; zero and nonzero offsets; angles 0, +-90, 180, 360, 1e4 deg;
//! zero-width intervals; zero and negative chords.

use proptest::prelude::*;
use volar_geom::Vec3;
use volar_geom::placement::{DTR, Placement, SectionInput, place_interval, surface_intervals};
use volar_io::avl::parse_avl_in;
use volar_testdata::{probe_text, workspace_root};

struct Case {
    k: usize,
    placement: Placement,
    left: SectionInput,
    right: SectionInput,
    out: [f64; 15],
}

fn nums(f: &[&str]) -> Vec<f64> {
    f.iter().map(|s| s.parse::<f64>().unwrap()).collect()
}

fn probe() -> (f64, Vec<Case>) {
    let text = probe_text("section_place").unwrap();
    let mut dtr = f64::NAN;
    let mut cases: Vec<Case> = Vec::new();
    let mut pending: Option<(usize, Vec<f64>)> = None;
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.first() {
            Some(&"DTR") => dtr = f[1].parse().unwrap(),
            Some(&"CASE") => pending = Some((f[1].parse().unwrap(), nums(&f[2..]))),
            Some(&"CASE2") => {
                let (k, mut v) = pending.take().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), k);
                v.extend(nums(&f[2..]));
                assert_eq!(v.len(), 17);
                // The probe converts the degrees with its own DTR; VOLAR's
                // `SectionInput::of_surface` and `Placement::of_surface` use
                // the same product (checked in `degrees_convert_as_avl`).
                cases.push(Case {
                    k,
                    placement: Placement {
                        scale: [v[0], v[1], v[2]],
                        translate: [v[3], v[4], v[5]],
                        add_inc: v[6] * DTR,
                    },
                    left: SectionInput {
                        le: [v[7], v[8], v[9]],
                        chord: v[13],
                        ainc: v[15] * DTR,
                    },
                    right: SectionInput {
                        le: [v[10], v[11], v[12]],
                        chord: v[14],
                        ainc: v[16] * DTR,
                    },
                    out: [0.0; 15],
                });
            }
            Some(&"OUT") => {
                let c = cases.last_mut().unwrap();
                assert_eq!(f[1].parse::<usize>().unwrap(), c.k);
                let v = nums(&f[2..]);
                c.out.copy_from_slice(&v);
            }
            _ => {}
        }
    }
    (dtr, cases)
}

/// sin and cos come from the system's libm: bit for bit on Linux (where
/// gfortran and Rust call the same glibc), 1e-12 of the chord elsewhere.
fn same_trig(a: f64, b: f64, scale: f64) -> bool {
    if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= 1e-12 * scale.abs().max(1e-300)
    }
}

#[test]
fn dtr_is_avls() {
    let (dtr, cases) = probe();
    assert_eq!(dtr.to_bits(), DTR.to_bits());
    assert_eq!((4.0 * 1.0f64.atan() / 180.0).to_bits(), DTR.to_bits());
    assert_eq!(cases.len(), 600);
}

#[test]
fn matches_avl_makesurf_placement() {
    let (_, cases) = probe();
    let (mut zero_width, mut neg_chord, mut zero_scale) = (0, 0, 0);
    for c in &cases {
        let got = place_interval(&c.placement, &c.left, &c.right);
        let (l, r) = (got.left, got.right);
        // Products, sums and the square root are exact IEEE operations:
        // bit for bit on every system.
        let exact = [
            l.le.x, l.le.y, l.le.z, r.le.x, r.le.y, r.le.z, got.width, l.chord, r.chord, l.ainc,
            r.ainc,
        ];
        for (i, (g, w)) in exact.iter().zip(&c.out[..11]).enumerate() {
            assert_eq!(
                g.to_bits(),
                w.to_bits(),
                "case {} value {i}: {g:e} vs AVL {w:e}",
                c.k
            );
        }
        let trig = [
            (l.chsin, l.chord),
            (r.chsin, r.chord),
            (l.chcos, l.chord),
            (r.chcos, r.chord),
        ];
        for (i, ((g, ch), w)) in trig.iter().zip(&c.out[11..]).enumerate() {
            assert!(
                same_trig(*g, *w, *ch),
                "case {} chsin/chcos {i}: {g:e} vs AVL {w:e}",
                c.k
            );
        }
        zero_width += usize::from(got.width == 0.0);
        neg_chord += usize::from(r.chord < 0.0);
        zero_scale += usize::from(c.placement.scale.contains(&0.0));
    }
    // The edge cases the probe is built to cover are really there.
    assert!(zero_width >= 50, "{zero_width}");
    assert!(neg_chord >= 50, "{neg_chord}");
    assert!(zero_scale >= 100, "{zero_scale}");
}

fn sample_files() -> Vec<std::path::PathBuf> {
    let dir = workspace_root().join("reference/avl-3.52/runs");
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "avl"))
        .collect();
    out.sort();
    out
}

/// The degree conversions VOLAR uses for a parsed file are AVL's products,
/// and every sample surface gives one interval per pair of sections whose
/// values are the placement of the sections as written.
#[test]
fn degrees_convert_as_avl() {
    let src = "T\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nW\n4 1.0 6 1.0\nSCALE\n2 -0.5 3\n\
               TRANSLATE\n1 2 -3\nANGLE\n2.25\nSECTION\n0.1 0 0.2 1.5 -1.75\n\
               SECTION\n0.3 4 0.5 0.75 3.5\nSECTION\n0.5 6 0.9 0.5 0\n";
    let file = parse_avl_in(src, std::path::Path::new(".")).unwrap();
    let s = &file.surfaces[0];
    let p = Placement::of_surface(s);
    assert_eq!(p.add_inc.to_bits(), (2.25 * DTR).to_bits());
    assert_eq!(p.scale, [2.0, -0.5, 3.0]);
    assert_eq!(p.translate, [1.0, 2.0, -3.0]);
    let secs = SectionInput::of_surface(s);
    assert_eq!(secs[0].ainc.to_bits(), (-1.75 * DTR).to_bits());
    assert_eq!(secs[1].ainc.to_bits(), (3.5 * DTR).to_bits());
    let iv = surface_intervals(s);
    assert_eq!(iv.len(), 2);
    let left = Vec3::new(2.0 * 0.1 + 1.0, -0.5 * 0.0 + 2.0, 3.0 * 0.2 - 3.0);
    let right = Vec3::new(2.0 * 0.3 + 1.0, -0.5 * 4.0 + 2.0, 3.0 * 0.5 - 3.0);
    assert_eq!(iv[0].left.le, left);
    assert_eq!(iv[0].right.le, right);
    assert_eq!(right.y, 0.0);
    assert_eq!(iv[0].right, iv[1].left);
    assert_eq!((iv[0].left.chord, iv[0].right.chord), (3.0, 1.5));
    assert_eq!(iv[1].right.chord, 1.0);
    assert_eq!(iv[0].left.ainc, -1.75 * DTR + 2.25 * DTR);
    let (dy, dz) = (right.y - left.y, right.z - left.z);
    assert_eq!(iv[0].width, (dy * dy + dz * dz).sqrt());
    assert!((iv[0].width - (4.0f64 + 0.81).sqrt()).abs() < 1e-14);
}

#[test]
fn every_sample_surface_places() {
    let mut surfaces = 0;
    let mut moved = 0;
    for path in sample_files() {
        let src = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        let Ok(file) = parse_avl_in(&src, path.parent().unwrap()) else {
            continue;
        };
        for s in &file.surfaces {
            let iv = surface_intervals(s);
            assert_eq!(
                iv.len(),
                s.sections.len().saturating_sub(1),
                "{}",
                path.display()
            );
            let p = Placement::of_surface(s);
            let identity = p.scale == [1.0; 3] && p.translate == [0.0; 3] && p.add_inc == 0.0;
            for (k, w) in iv.iter().enumerate() {
                for (sec, placed) in [(&s.sections[k], w.left), (&s.sections[k + 1], w.right)] {
                    let want = Vec3::new(
                        p.scale[0] * sec.xle[0] + p.translate[0],
                        p.scale[1] * sec.xle[1] + p.translate[1],
                        p.scale[2] * sec.xle[2] + p.translate[2],
                    );
                    assert_eq!(placed.le, want, "{}", path.display());
                    assert_eq!(placed.chord, p.scale[0] * sec.chord);
                    assert_eq!(placed.ainc, sec.ainc_deg * DTR + p.add_inc);
                    if identity {
                        assert_eq!(placed.le, Vec3::new(sec.xle[0], sec.xle[1], sec.xle[2]));
                        assert_eq!(placed.chord, sec.chord);
                    }
                }
            }
            moved += usize::from(!identity);
            surfaces += 1;
        }
    }
    assert!(surfaces >= 100, "{surfaces}");
    assert!(moved >= 30, "{moved}");
}

fn section() -> impl Strategy<Value = SectionInput> {
    (
        [-50.0..50.0f64, -50.0..50.0f64, -50.0..50.0f64],
        -5.0..5.0f64,
        -3.2..3.2f64,
    )
        .prop_map(|(le, chord, ainc)| SectionInput { le, chord, ainc })
}

proptest! {
    /// The identity placement changes nothing, bit for bit.
    #[test]
    fn identity_placement(a in section(), b in section()) {
        let p = Placement { scale: [1.0; 3], translate: [0.0; 3], add_inc: 0.0 };
        let iv = place_interval(&p, &a, &b);
        prop_assert_eq!(iv.left.le, Vec3::new(a.le[0], a.le[1], a.le[2]));
        prop_assert_eq!(iv.right.le, Vec3::new(b.le[0], b.le[1], b.le[2]));
        prop_assert_eq!((iv.left.chord, iv.right.chord), (a.chord, b.chord));
        prop_assert_eq!((iv.left.ainc, iv.right.ainc), (a.ainc, b.ainc));
        // `place` takes the sine and the cosine of one angle, which the
        // compiler may fuse into one `sincos` call (Apple's differs from
        // `sin` alone in the last bit), so compare with `sin_cos` too.
        let (sa, ca) = a.ainc.sin_cos();
        let (sb, cb) = b.ainc.sin_cos();
        prop_assert_eq!((iv.left.chsin, iv.left.chcos), (a.chord * sa, a.chord * ca));
        prop_assert_eq!((iv.right.chsin, iv.right.chcos), (b.chord * sb, b.chord * cb));
    }

    /// x scale and offset, and the angle, never change the y-z width; a
    /// uniform y-z scale s multiplies it by |s|; y-z offsets cancel to
    /// rounding.
    #[test]
    fn width_rules(a in section(), b in section(), sx in -10.0..10.0f64,
                   tx in -100.0..100.0f64, ang in -7.0..7.0f64, s in 0.01..20.0f64,
                   neg in any::<bool>(), ty in -1.0..1.0f64, tz in -1.0..1.0f64) {
        let id = Placement { scale: [1.0; 3], translate: [0.0; 3], add_inc: 0.0 };
        let w0 = place_interval(&id, &a, &b).width;
        let px = Placement { scale: [sx, 1.0, 1.0], translate: [tx, 0.0, 0.0], add_inc: ang };
        prop_assert_eq!(place_interval(&px, &a, &b).width, w0);
        let s = if neg { -s } else { s };
        let ps = Placement { scale: [1.0, s, s], translate: [0.0; 3], add_inc: 0.0 };
        let ws = place_interval(&ps, &a, &b).width;
        // Each end is rounded once when scaled, so the error is a few ulps of
        // the coordinates, not of the width (which may be much smaller).
        let big = [a.le[1], a.le[2], b.le[1], b.le[2]].iter().fold(w0, |m, v| m.max(v.abs()));
        prop_assert!((ws - s.abs() * w0).abs() <= 1e-15 * s.abs() * big, "{} vs {}", ws, s.abs() * w0);
        let pt = Placement { scale: [1.0; 3], translate: [0.0, ty, tz], add_inc: 0.0 };
        let wt = place_interval(&pt, &a, &b).width;
        prop_assert!((wt - w0).abs() <= 1e-13 * (1.0 + w0), "{} vs {}", wt, w0);
    }

    /// The angle adds to both ends' incidence, and CHSIN, CHCOS give back
    /// the chord: chsin^2 + chcos^2 = chord^2.
    #[test]
    fn angle_and_chord(a in section(), b in section(), ang in -7.0..7.0f64, sx in -10.0..10.0f64) {
        let p = Placement { scale: [sx, 1.0, 1.0], translate: [0.0; 3], add_inc: ang };
        let iv = place_interval(&p, &a, &b);
        prop_assert_eq!(iv.left.ainc, a.ainc + ang);
        prop_assert_eq!(iv.right.ainc, b.ainc + ang);
        for (end, sec) in [(iv.left, a), (iv.right, b)] {
            prop_assert_eq!(end.chord, sx * sec.chord);
            let c2 = end.chsin * end.chsin + end.chcos * end.chcos;
            prop_assert!((c2 - end.chord * end.chord).abs() <= 1e-14 * (1e-300 + end.chord * end.chord));
        }
    }
}
