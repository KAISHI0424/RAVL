//! T246: the control-surface data of every strip and vortex against AVL's
//! own. Probe `control_input` runs AVL 3.52's INPUT (one fresh process per
//! file) on every sample with a `CONTROL` line (37 files) and the 16
//! 18 `controls-geom` scenario files (trailing- and leading-edge controls, a
//! hinge changing side, given and default hinge vectors under `SCALE`,
//! lines on one end only, repeated lines, hinges outside the chord, zero
//! gains, 16-character names, a zero-length default hinge, default numbers,
//! zero chords, and a chord changing sign, where AVL's `MIN(1, MAX(0, f))`
//! turns a NaN fraction into 0)
//! and prints per strip and control variable `VHINGE`, `PHINGE` and
//! `VREFL`, and per vortex `DCONTROL`.
//!
//! The probe's AVL runs one process per file, so its arrays start at zero.
//! VOLAR numbers the control lines with `control_numbers` and builds each
//! surface's data with `surface_controls`. The surfaces from the file are
//! compared (the `YDUPLICATE` images are T253's): bit for bit on Linux,
//! 1e-10 relative to the surface's size elsewhere (1e-12 for `DCONTROL`);
//! NaN where AVL prints NaN.

use std::collections::BTreeMap;

use volar_geom::input::{control_counts, control_numbers, control_slots};
use volar_geom::strips::{StripControl, StripControls, image_controls, surface_controls};
use volar_testdata::{probes_dir, workspace_root};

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
    nstrip: usize,
    ncontrol: usize,
    names: Vec<String>,
    surfs: Vec<Surf>,
    /// Strip j -> (IJFRST, NVSTRP).
    strips: BTreeMap<usize, (usize, usize)>,
    /// (strip j, control n) -> VHINGE, PHINGE, VREFL.
    hinges: BTreeMap<(usize, usize), [f64; 7]>,
    /// Vortex i -> DCONTROL per control.
    dcontrol: BTreeMap<usize, Vec<f64>>,
}

/// A file as AVL reads it: its bytes, as UTF-8 or else Latin-1.
fn read_file(dir: &std::path::Path, name: &str) -> volar_io::avl::AvlFile {
    let bytes = std::fs::read(dir.join(name)).unwrap();
    volar_io::avl::parse_avl_bytes_in_checking(&bytes, dir, |_| Ok(()))
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| panic!("bad number {s}"))
}

fn runs() -> (usize, Vec<FileRun>) {
    // AVL prints names as the file's bytes: a Latin-1 file's names are not
    // UTF-8 (utf8-lines/w07), so each line is read as UTF-8 or else Latin-1.
    let probe = "control_input";
    let bytes = std::fs::read(probes_dir().join(format!("{probe}.txt"))).unwrap();
    let text: String = bytes
        .split_inclusive(|&b| b == b'\n')
        .map(|l| volar_io::text::decode(l).text.into_owned())
        .collect();
    let mut tried = 0;
    let mut out: Vec<FileRun> = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |k: usize| f[k].parse::<usize>().unwrap();
        match f.first() {
            Some(&"TRY") => tried += 1,
            Some(&"FILE") => {
                assert_eq!(f[2], "0", "{line}");
                let (label, name) = f[1].split_once('/').unwrap();
                out.push(FileRun {
                    label: label.to_string(),
                    name: name.to_string(),
                    nstrip: n(4),
                    ncontrol: n(6),
                    ..Default::default()
                });
            }
            Some(&"NAME") => {
                let r = out.last_mut().unwrap();
                assert_eq!(n(1), r.names.len() + 1);
                r.names.push(f.get(2).copied().unwrap_or("").to_string());
            }
            Some(&"SURF") => {
                let r = out.last_mut().unwrap();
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
                assert!(r.strips.insert(n(1), (n(2), n(3))).is_none(), "{line}");
            }
            Some(&"H") => {
                let r = out.last_mut().unwrap();
                let mut v = [0.0; 7];
                for (k, s) in f[3..10].iter().enumerate() {
                    v[k] = num(s);
                }
                assert_eq!(f.len(), 10, "{line}");
                assert!(r.hinges.insert((n(1), n(2)), v).is_none(), "{line}");
            }
            Some(&"D") => {
                let r = out.last_mut().unwrap();
                let v: Vec<f64> = f[2..].iter().map(|s| num(s)).collect();
                assert_eq!(v.len(), r.ncontrol, "{line}");
                assert!(r.dcontrol.insert(n(1), v).is_none(), "{line}");
            }
            _ => {}
        }
    }
    (tried, out)
}

fn same(a: f64, b: f64, tol: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        a.is_nan() && b.is_nan()
    } else if volar_testdata::GLIBC_MATH {
        a.to_bits() == b.to_bits()
    } else {
        (a - b).abs() <= tol
    }
}

const NAMES: [&str; 7] = ["VHx", "VHy", "VHz", "PHx", "PHy", "PHz", "VREFL"];

fn dir_of(label: &str) -> std::path::PathBuf {
    match label {
        "runs" => workspace_root().join("reference/avl-3.52/runs"),
        l => workspace_root().join("tests/data/avl-quirks").join(l),
    }
}

/// AVL's arrays start at zero: the data of variables declared after a
/// surface was built stays `+0.0`.
fn pad(mut sc: Vec<StripControls>, n: usize) -> Vec<StripControls> {
    for c in &mut sc {
        c.controls.resize(n, StripControl::NONE);
        for d in &mut c.deflection {
            d.resize(n, 0.0);
        }
    }
    sc
}

#[derive(Default, Debug)]
struct Seen {
    hinges: usize,
    active: usize,
    from_le: usize,
    given_axis: usize,
    dcontrol: usize,
    partial: usize,
    nan: usize,
    negative_refl: usize,
    later: usize,
}

fn compare(runs: &[FileRun]) -> Seen {
    let mut seen = Seen::default();
    for r in runs {
        let dir = dir_of(&r.label);
        let file = read_file(&dir, &r.name);
        // AVL's control names and count.
        assert_eq!(file.control_names(), r.names, "{}", r.name);
        assert_eq!(r.names.len(), r.ncontrol, "{}", r.name);
        let numbers = control_numbers(&file);
        let slots = control_slots(&file);
        let counts = control_counts(&file);
        assert_eq!(numbers.len(), file.surfaces.len());
        assert_eq!(slots.len(), file.surfaces.len());
        assert_eq!(
            counts.last().copied().unwrap_or(0),
            r.ncontrol,
            "{}",
            r.name
        );
        let real: Vec<&Surf> = r.surfs.iter().filter(|s| s.imags == 1).collect();
        assert_eq!(real.len(), file.surfaces.len(), "{}", r.name);
        for ((((avl, s), nums), sl), &count) in real
            .iter()
            .zip(&file.surfaces)
            .zip(&numbers)
            .zip(&slots)
            .zip(&counts)
        {
            let what = format!("{} surface {}", r.name, s.name);
            assert_eq!(avl.name, s.name.trim_end(), "{what}");
            for (sec, n) in s.sections.iter().zip(nums) {
                assert_eq!(sec.controls.len(), n.len(), "{what}");
                for (c, &k) in sec.controls.iter().zip(n) {
                    assert!(k < r.ncontrol, "{what}");
                    let full = c.name_bytes.len() >= 16;
                    assert!(full || r.names[k] == c.name, "{what}: {}", c.name);
                }
            }
            let got = surface_controls(s, sl, count).unwrap();
            assert!(got.iter().all(|c| c.controls.len() == count), "{what}");
            seen.later += usize::from(count < r.ncontrol);
            let got = pad(got, r.ncontrol);
            assert_eq!(got.len(), avl.nj, "{what}");
            let size = r
                .hinges
                .range((avl.jfrst, 0)..(avl.jfrst + avl.nj, 0))
                .flat_map(|(_, v)| v[3..6].iter())
                .filter(|x| x.is_finite())
                .fold(1.0f64, |m, x| m.max(x.abs()));
            for (k, sc) in got.iter().enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, nvstrp)) = r.strips.get(&j) else {
                    continue;
                };
                assert_eq!(ijfrst, avl.ifrst + k * avl.nk, "{what}: strip {j}");
                assert_eq!(sc.controls.len(), r.ncontrol, "{what}");
                for (n, c) in sc.controls.iter().enumerate() {
                    let w = r.hinges[&(j, n + 1)];
                    let g = [
                        c.hinge.x,
                        c.hinge.y,
                        c.hinge.z,
                        c.hinge_point.x,
                        c.hinge_point.y,
                        c.hinge_point.z,
                        c.reflect,
                    ];
                    for (m, (a, b)) in g.iter().zip(&w).enumerate() {
                        let tol = if m < 3 { 1e-12 } else { 1e-10 * size };
                        assert!(
                            same(*a, *b, tol),
                            "{what}: strip {j} control {} {} {a:e} vs AVL {b:e}",
                            n + 1,
                            NAMES[m]
                        );
                    }
                    seen.hinges += 1;
                    if c.gain != 0.0 || c.hinge != volar_geom::Vec3::ZERO {
                        seen.active += 1;
                        // Moving part from the leading edge: LE controls
                        // and hinges at x/c 0.
                        seen.from_le += usize::from(c.x_le == 0.0);
                        seen.negative_refl += usize::from(c.reflect < 0.0);
                    }
                    seen.nan += usize::from(g.iter().any(|x| x.is_nan()));
                }
                assert_eq!(sc.deflection.len(), nvstrp, "{what}: strip {j}");
                for (iv, d) in sc.deflection.iter().enumerate() {
                    let w = &r.dcontrol[&(ijfrst + iv)];
                    for (n, (a, b)) in d.iter().zip(w).enumerate() {
                        assert!(
                            same(*a, *b, 1e-12 * (1.0 + b.abs())),
                            "{what}: strip {j} vortex {} control {} DCONTROL {a:e} vs AVL {b:e}",
                            iv + 1,
                            n + 1
                        );
                        seen.dcontrol += 1;
                        let g = sc.controls[n].gain;
                        seen.partial += usize::from(*b != 0.0 && *b != g && b.is_finite());
                    }
                }
            }
        }
        // Given hinge axes, from the file.
        seen.given_axis += file
            .surfaces
            .iter()
            .flat_map(|s| &s.sections)
            .flat_map(|c| &c.controls)
            .filter(|c| c.hinge_axis != [0.0; 3])
            .count();
        assert!(r.nstrip >= r.strips.len());
    }
    seen
}

#[test]
fn every_sample_control_matches_avl() {
    let (tried, runs) = runs();
    assert_eq!((tried, runs.len()), (68, 68));
    let seen = compare(&runs);
    // Every printed strip and vortex of a surface from a file is compared.
    let (printed_h, printed_d): (usize, usize) = runs
        .iter()
        .map(|r| {
            let mut h = 0;
            let mut d = 0;
            for s in r.surfs.iter().filter(|s| s.imags == 1) {
                for &(_, nv) in r.strips.range(s.jfrst..s.jfrst + s.nj).map(|(_, v)| v) {
                    h += r.ncontrol;
                    d += nv * r.ncontrol;
                }
            }
            (h, d)
        })
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert_eq!(
        (seen.hinges, seen.dcontrol),
        (printed_h, printed_d),
        "{seen:?}"
    );
    // Strips under a control, elements partly on a moving part, strips
    // whose moving part starts at the leading edge.
    assert!(seen.active > 400, "{seen:?}");
    assert!(seen.partial > 300, "{seen:?}");
    assert!(seen.from_le > 50, "{seen:?}");
    assert!(seen.given_axis > 10, "{seen:?}");
    assert!(seen.negative_refl > 10, "{seen:?}");
    assert!(seen.nan > 0, "{seen:?}");
    // Surfaces built before some control variable was declared.
    assert!(seen.later > 10, "{seen:?}");
}

/// T253: every `YDUPLICATE` image strip's control data AVL prints (the
/// image built by SDUPL right after its surface) equals `image_controls` of
/// VOLAR's data for that surface: `VHINGE` and `PHINGE` mirrored, `VREFL`
/// kept and `DCONTROL` times `-SgnDup`; bit for bit on Linux.
#[test]
fn every_image_control_matches_avl() {
    let (_, runs) = runs();
    let (mut images, mut hinges, mut dcontrol, mut aileron, mut flap, mut later) =
        (0, 0, 0, 0, 0, 0);
    for r in &runs {
        let dir = dir_of(&r.label);
        let file = read_file(&dir, &r.name);
        let numbers = control_slots(&file);
        let counts = control_counts(&file);
        let mut real = file.surfaces.iter().zip(&numbers).zip(&counts);
        let mut last = None;
        for avl in &r.surfs {
            if avl.imags == 1 {
                let ((s, nums), &count) = real.next().unwrap();
                last = Some((
                    surface_controls(s, nums, count).unwrap(),
                    s.y_duplicate,
                    count,
                ));
                continue;
            }
            assert_eq!(avl.imags, -1);
            let what = format!("{} image {}", r.name, avl.name);
            let (sc, ydup, count) = last.take().expect("an image follows its surface");
            let got = image_controls(&sc, ydup.expect("the surface has YDUPLICATE"));
            later += usize::from(count < r.ncontrol);
            let got = pad(got, r.ncontrol);
            assert_eq!(got.len(), avl.nj, "{what}");
            for (k, g) in got.iter().enumerate() {
                let j = avl.jfrst + k;
                let Some(&(ijfrst, nvstrp)) = r.strips.get(&j) else {
                    continue;
                };
                assert_eq!(ijfrst, avl.ifrst + k * avl.nk, "{what}: strip {j}");
                for (n, c) in g.controls.iter().enumerate() {
                    let w = r.hinges[&(j, n + 1)];
                    let v = [
                        c.hinge.x,
                        c.hinge.y,
                        c.hinge.z,
                        c.hinge_point.x,
                        c.hinge_point.y,
                        c.hinge_point.z,
                        c.reflect,
                    ];
                    for (m, (a, b)) in v.iter().zip(&w).enumerate() {
                        assert!(
                            same(*a, *b, 1e-10 * (1.0 + b.abs())),
                            "{what}: strip {j} control {} {} {a:e} vs AVL {b:e}",
                            n + 1,
                            NAMES[m]
                        );
                    }
                    hinges += 1;
                    aileron += usize::from(c.reflect < 0.0 && c.gain != 0.0);
                    flap += usize::from(c.reflect > 0.0 && c.gain != 0.0);
                }
                assert_eq!(g.deflection.len(), nvstrp, "{what}: strip {j}");
                for (iv, d) in g.deflection.iter().enumerate() {
                    let w = &r.dcontrol[&(ijfrst + iv)];
                    for (n, (a, b)) in d.iter().zip(w).enumerate() {
                        assert!(
                            same(*a, *b, 1e-12 * (1.0 + b.abs())),
                            "{what}: strip {j} vortex {} control {} DCONTROL {a:e} vs AVL {b:e}",
                            iv + 1,
                            n + 1
                        );
                        // The gain times the fraction still gives it.
                        if b.is_finite() && g.controls[n].gain != 0.0 {
                            assert!(*a / g.controls[n].gain >= -1e-15, "{what}");
                        }
                        dcontrol += 1;
                    }
                }
            }
            images += 1;
        }
    }
    let (printed_h, printed_d): (usize, usize) = runs
        .iter()
        .map(|r| {
            let (mut h, mut d) = (0, 0);
            for s in r.surfs.iter().filter(|s| s.imags == -1) {
                for (_, &(_, nv)) in r.strips.range(s.jfrst..s.jfrst + s.nj) {
                    h += r.ncontrol;
                    d += nv * r.ncontrol;
                }
            }
            (h, d)
        })
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert_eq!((hinges, dcontrol), (printed_h, printed_d));
    assert!(images > 30, "{images}");
    // Image strips under an aileron (SgnDup -1) and under a flap (SgnDup 1).
    assert!(aileron > 50, "{aileron}");
    assert!(flap > 50, "{flap}");
    // Images of surfaces built before a control was declared: +0.0 there.
    assert!(later > 5, "{later}");
}

mod props {
    use proptest::prelude::*;
    use volar_geom::input::control_slots;
    use volar_geom::strips::{surface_controls, surface_vortices};
    use volar_io::avl::parse_avl_in;

    fn file(n_chord: i32, c: (f64, f64), xh: (f64, f64), g: (f64, f64), t: [f64; 3]) -> String {
        format!(
            "props\n0.0\n0 0 0.0\n1 1 1\n0 0 0\nSURFACE\nW\n{n_chord} 1.0 5 1.0\n\
             TRANSLATE\n{} {} {}\n\
             SECTION\n0 0 0 {} 0\nCONTROL\nf {} {} 0 0 0 1\n\
             SECTION\n0.3 2 0.1 {} 0\nCONTROL\nf {} {} 0 0 0 1\n",
            t[0], t[1], t[2], c.0, g.0, xh.0, c.1, g.1, xh.1
        )
    }

    proptest! {
        /// The deflected elements cover exactly the moving part: per strip,
        /// the sum of DCONTROL times DXV is the gain times the moving
        /// part's length (within the chord); the hinge axis is a unit
        /// vector, and TRANSLATE moves the hinge point but not the axis.
        #[test]
        fn deflection_covers_the_moving_part(
            n_chord in 1i32..30,
            c0 in 0.2f64..3.0, c1 in 0.2f64..3.0,
            x0 in -0.9f64..0.95, x1 in -0.9f64..0.95,
            g0 in -3.0f64..3.0, g1 in -3.0f64..3.0,
            t in prop::array::uniform3(-5.0f64..5.0),
        ) {
            // Keep the hinge on one side across the interval.
            let x1 = if x0 >= 0.0 { x1.abs() } else { -x1.abs() };
            let dir = std::path::Path::new(".");
            let a = parse_avl_in(&file(n_chord, (c0, c1), (x0, x1), (g0, g1), [0.0; 3]), dir).unwrap();
            let b = parse_avl_in(&file(n_chord, (c0, c1), (x0, x1), (g0, g1), t), dir).unwrap();
            let s = &a.surfaces[0];
            let got = surface_controls(s, &control_slots(&a)[0], 1).unwrap();
            let moved = surface_controls(&b.surfaces[0], &control_slots(&b)[0], 1).unwrap();
            let vort = surface_vortices(s).unwrap();
            prop_assert_eq!(got.len(), 5);
            for ((sc, mv), vs) in got.iter().zip(&moved).zip(&vort) {
                let c = sc.controls[0];
                let chord = vs[0].chordv;
                prop_assert!((c.hinge.length() - 1.0).abs() <= 1e-15);
                prop_assert_eq!(c.hinge, mv.controls[0].hinge);
                let shift = mv.controls[0].hinge_point - c.hinge_point;
                prop_assert!((shift.x - t[0]).abs() <= 1e-12 * (1.0 + t[0].abs() + c.hinge_point.x.abs()));
                let covered: f64 = sc.deflection.iter().zip(vs).map(|(d, v)| d[0] * v.dxv).sum();
                let len = c.x_te.min(chord) - c.x_le.max(0.0);
                prop_assert!(
                    (covered - c.gain * len).abs() <= 1e-12 * (1.0 + c.gain.abs()) * chord,
                    "{} vs {}", covered, c.gain * len
                );
                for d in &sc.deflection {
                    prop_assert!(d[0].abs() <= c.gain.abs() * (1.0 + 1e-15));
                }
            }
        }
    }
}

/// AVL's own LOAD summary of each `controls-geom` file (the scenario log)
/// agrees with the probe's counts: control variables, strips and vortices.
#[test]
fn controls_geom_log_matches_the_probe() {
    let (_, runs) = runs();
    let log =
        std::fs::read_to_string(workspace_root().join("tests/data/avl-quirks/controls-geom.txt"))
            .unwrap()
            .replace("\r\n", "\n");
    let mut checked = 0;
    for r in runs.iter().filter(|r| r.label == "controls-geom") {
        let stem = r.name.trim_end_matches(".avl");
        let get = |what: &str| -> usize {
            let lines: Vec<&str> = log
                .lines()
                .filter_map(|l| l.strip_prefix(&format!("{stem} {what} ")))
                .collect();
            assert_eq!(lines.len(), 1, "{stem} {what}");
            lines[0].parse().unwrap()
        };
        assert_eq!(get("controls"), r.ncontrol, "{stem}");
        assert_eq!(get("strips"), r.nstrip, "{stem}");
        let nvor: usize = r.surfs.iter().map(|s| s.nj * s.nk).sum();
        assert_eq!(get("vortices"), nvor, "{stem}");
        checked += 1;
    }
    assert_eq!(checked, 18);
}
