//! T2795: the surface pressure from the airfoils' thickness (`CPTHK`,
//! `SRCPANEL`) against AVL 3.52's: the mean of the two pressures of every
//! element in `tests/data/cpoml/*.dat`, which the lattice's load cancels
//! from. (All 55 samples, 23,868 elements, held the same bound when the
//! data was recorded; 28 of them are kept.)

mod common;

use proptest::prelude::*;
use std::path::PathBuf;
use volar_aero::oml::{source_panel, thickness_pressures};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::{Mesh, Surface};
use volar_testdata::{GLIBC_MATH, runs_dir, workspace_root};

fn mesh(name: &str) -> Mesh {
    let own = workspace_root().join(format!("tests/data/cpoml/files/{name}.avl"));
    let path: PathBuf = if own.is_file() {
        own
    } else {
        runs_dir().join(format!("{name}.avl"))
    };
    let bytes = std::fs::read(&path).unwrap();
    let dir = path.parent().unwrap();
    let file = load_avl_bytes(&bytes, dir).unwrap();
    Mesh::from_avl(&file, dir, volar_io::text::decode(&bytes).latin1).unwrap()
}

/// The strips of a surface as `CPDUMP` writes them: left to right.
fn order(m: &Mesh, s: &Surface) -> Vec<usize> {
    let r = s.first_strip..s.first_strip + s.n_span;
    let y = |j: usize| m.strips[j].le_left.y;
    if s.n_span == 1 || y(r.end - 1) > y(r.start) {
        r.collect()
    } else {
        r.rev().collect()
    }
}

/// `cp_lo` and `cp_up` of every element line of a recorded file.
fn pressures(name: &str) -> Vec<[f64; 2]> {
    let path = workspace_root().join(format!("tests/data/cpoml/{name}.dat"));
    let bytes = std::fs::read(path).unwrap();
    let text = volar_io::text::decode(&bytes).text;
    let mut out = Vec::new();
    let mut inside = false;
    for l in text.lines() {
        if l.starts_with("ELEMENT_CP") {
            inside = true;
        } else if l == "SURFACE" {
            inside = false;
        } else if inside {
            let w: Vec<f64> = l.split_whitespace().map(|w| w.parse().unwrap()).collect();
            assert_eq!(w.len(), 8, "{name}: {l}");
            out.push([w[6], w[7]]);
        }
    }
    out
}

/// A strip that is flat but for round-off: no thickness anywhere, but not
/// exactly none (T2801).
fn round_off(m: &Mesh, j: usize) -> bool {
    let st = &m.strips[j];
    let v = m.vortices[st.first_vortex..].iter().take(st.n_vortices);
    let half = v.map(|v| {
        let [a, b] = &v.aft_nodes;
        0.25 * ((a.z_upper + b.z_upper) - (a.z_lower + b.z_lower)).abs()
    });
    let half = half.fold(0.0f64, f64::max);
    half > 0.0 && half < 1e-14 * st.chord
}

#[test]
fn every_recorded_element_has_avls_thickness_pressure() {
    let (mut files, mut elements, mut nan, mut flat) = (0, 0, 0, 0);
    let mut noise = Vec::new();
    let mut worst = (0.0f64, String::new());
    for e in std::fs::read_dir(workspace_root().join("tests/data/cpoml")).unwrap() {
        let file = e.unwrap().file_name().into_string().unwrap();
        let Some(name) = file.strip_suffix(".dat") else {
            continue;
        };
        files += 1;
        let m = mesh(name);
        let got = thickness_pressures(&m);
        assert_eq!(got.len(), m.vortices.len());
        let want = pressures(name);
        assert_eq!(want.len(), got.len(), "{name}");
        let peak = want.iter().flatten().filter(|c| c.is_finite());
        let peak = peak.fold(1.0f64, |a, c| a.max(c.abs()));
        let mut it = want.iter();
        for s in &m.surfaces {
            for j in order(&m, s) {
                let st = &m.strips[j];
                // d81's fuselage is flat there; AVL's file has noise.
                let flat_strip = name == "d81" && s.name.starts_with("Fuselage") && {
                    let k = j - s.first_strip;
                    k < 3
                };
                if flat_strip {
                    noise.push((j - s.first_strip, round_off(&m, j)));
                } else {
                    assert!(!round_off(&m, j), "{name}, strip {j}");
                }
                let elements_of = got[st.first_vortex..].iter().take(st.n_vortices);
                for (i, &g) in elements_of.enumerate() {
                    let [lo, up] = it.next().unwrap();
                    let w = 0.5 * (lo + up);
                    elements += 1;
                    if flat_strip {
                        assert_eq!(g.to_bits(), 0, "{name}, strip {j}, element {i}");
                        assert!(w.abs() > 1e-6, "{name}, strip {j}: {w}");
                        continue;
                    }
                    assert_eq!(g.is_nan(), w.is_nan(), "{name}, strip {j}, element {i}");
                    if w.is_nan() {
                        nan += 1;
                        continue;
                    }
                    flat += usize::from(w.abs() < 1e-14 * peak);
                    let err = (g - w).abs() / peak;
                    if err > worst.0 {
                        worst = (err, format!("{name}, {}, strip {j}", s.name));
                    }
                }
            }
        }
        assert_eq!(it.next(), None);
    }
    println!("{files} files, {elements} elements, worst {worst:?}");
    assert_eq!((files, elements, nan), (29, 8117, 64));
    noise.sort_unstable();
    let strips: Vec<usize> = noise.iter().map(|n| n.0).collect();
    assert_eq!(strips, [0, 0, 1, 1, 2, 2]);
    // How the round-off falls depends on the math library.
    assert!(!GLIBC_MATH || noise.iter().all(|n| n.1));
    // Flat plates and vertical plates: no thickness, so no pressure.
    assert!(flat < elements - 3000, "{flat} without thickness pressure");
    let tol = if GLIBC_MATH { 2e-15 } else { 1e-12 };
    assert!(worst.0 <= tol, "{worst:?}");
}

/// A point source of unit strength spread evenly over the panel, summed
/// with Gauss points on many pieces.
fn spread_source(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    const PIECES: usize = 4000;
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let g = 0.5 / 3f64.sqrt();
    let mut v = [0.0; 2];
    #[allow(clippy::cast_precision_loss)]
    for k in 0..PIECES {
        for s in [0.5 - g, 0.5 + g] {
            let t = (k as f64 + s) / PIECES as f64;
            let r = [
                p[0] - a[0] - t * (b[0] - a[0]),
                p[1] - a[1] - t * (b[1] - a[1]),
            ];
            let w = 0.5 * len / PIECES as f64;
            let r2 = r[0] * r[0] + r[1] * r[1];
            v[0] += w * r[0] / (std::f64::consts::TAU * r2);
            v[1] += w * r[1] / (std::f64::consts::TAU * r2);
        }
    }
    v
}

#[test]
fn a_panel_seen_from_above_and_below_has_half_its_strength() {
    // A hair above and below the middle: the normal velocity is +-1/2, the
    // tangent one zero, whatever way the panel lies.
    for angle in [0.0f64, 0.4, 1.7, -2.5] {
        let (s, c) = angle.sin_cos();
        let (a, b) = ([1.0, 2.0], [1.0 + 3.0 * c, 2.0 + 3.0 * s]);
        let mid = [1.0 + 1.5 * c, 2.0 + 1.5 * s];
        for side in [1.0, -1.0] {
            let h = side * 1e-9;
            let [u, w] = source_panel([mid[0] - h * s, mid[1] + h * c], a, b);
            let (along, normal) = (u * c + w * s, -u * s + w * c);
            assert!(along.abs() < 1e-8, "{angle}: {along}");
            assert!((normal - 0.5 * side).abs() < 1e-8, "{angle}: {normal}");
        }
    }
    // A panel without length divides by zero, as in AVL.
    assert!(source_panel([1.0, 1.0], [0.0; 2], [0.0; 2])[0].is_nan());
}

/// Flat plates have no thickness pressure at all; a wing without camber has
/// the same one on its image; and the pressure doesn't depend on the scale.
#[test]
fn simple_wings() {
    let flat = mesh("hers");
    assert!(thickness_pressures(&flat).iter().all(|&c| c == 0.0));
    let m = mesh("bd");
    let cpt = thickness_pressures(&m);
    let mut scaled = m.clone();
    for st in &mut scaled.strips {
        for p in [&mut st.le_left, &mut st.le_right] {
            *p *= 8.0;
        }
    }
    for n in scaled.vortices.iter_mut().flat_map(|v| &mut v.aft_nodes) {
        n.xy = n.xy.map(|x| 8.0 * x);
        n.z_lower *= 8.0;
        n.z_upper *= 8.0;
    }
    assert_eq!(thickness_pressures(&scaled), cpt);
    let mut images = 0;
    for w in m.surfaces.windows(2).filter(|w| w[1].reflected) {
        let r = |s: &Surface| s.first_vortex..s.first_vortex + s.n_span * s.n_chord;
        for (a, b) in cpt[r(&w[0])].iter().zip(&cpt[r(&w[1])]) {
            assert!((a - b).abs() < 1e-14, "{}: {a} {b}", w[0].name);
        }
        images += 1;
    }
    assert!(images > 0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_panel_is_a_spread_of_point_sources(
        a in prop::array::uniform2(-2.0..2.0f64),
        angle in 0.0..std::f64::consts::TAU,
        len in 0.1..3.0f64,
        t in 0.0..1.0f64,
        h in 0.05..4.0f64,
        side in prop::bool::ANY,
    ) {
        let (s, c) = angle.sin_cos();
        let b = [a[0] + len * c, a[1] + len * s];
        let h = if side { h } else { -h };
        // Anywhere beside the panel, a distance `h` off its line.
        let at = 3.0 * len * (t - 0.5) + 0.5 * len;
        let p = [a[0] + at * c - h * s, a[1] + at * s + h * c];
        let got = source_panel(p, a, b);
        let want = spread_source(p, a, b);
        for k in 0..2 {
            prop_assert!((got[k] - want[k]).abs() < 1e-9, "{got:?} {want:?}");
        }
        // Turned round, the same panel.
        let back = source_panel(p, b, a);
        for k in 0..2 {
            prop_assert!((got[k] - back[k]).abs() < 1e-12, "{got:?} {back:?}");
        }
    }
}
