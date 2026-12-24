//! T2796: `cpoml.dat` (`CPDUMP`) against AVL 3.52's files in
//! `tests/data/cpoml`: the heads, the grid and the elements' centres line by
//! line, the pressures with the loads taken from the file.

mod common;

use std::path::PathBuf;
use volar_aero::oml::{PartialAirfoil, oml_surfaces, oml_text};
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{GLIBC_MATH, runs_dir, workspace_root};

fn mesh(name: &str) -> (Mesh, bool) {
    let own = workspace_root().join(format!("tests/data/cpoml/files/{name}.avl"));
    let path: PathBuf = if own.is_file() {
        own
    } else {
        runs_dir().join(format!("{name}.avl"))
    };
    let bytes = std::fs::read(&path).unwrap();
    let dir = path.parent().unwrap();
    let file = load_avl_bytes(&bytes, dir).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    (Mesh::from_avl(&file, dir, latin1).unwrap(), latin1)
}

fn recorded() -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(workspace_root().join("tests/data/cpoml"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|f| f.strip_suffix(".dat").map(str::to_owned))
        .collect();
    out.sort();
    out
}

/// The 23-column numbers of a grid or element line.
fn numbers(line: &str) -> Option<Vec<f64>> {
    let n = line.len() / 23;
    if 23 * n != line.len() || !(n == 6 || n == 8) {
        return None;
    }
    (0..n)
        .map(|k| line[23 * k..23 * (k + 1)].trim().parse().ok())
        .collect()
}

/// The loads `cp_up - cp_lo` of a recorded file, in the lattice's order.
fn loads(m: &Mesh, text: &str) -> Vec<f64> {
    let mut rows = text.lines().filter_map(numbers).filter(|v| v.len() == 8);
    let mut dcp = vec![f64::NAN; m.vortices.len()];
    for s in &m.surfaces {
        let mut order: Vec<usize> = (s.first_strip..s.first_strip + s.n_span).collect();
        let y = |j: usize| m.strips[j].le_left.y;
        if s.n_span > 1 && y(order[s.n_span - 1]) <= y(order[0]) {
            order.reverse();
        }
        for j in order {
            for k in 0..m.strips[j].n_vortices {
                let v = rows.next().unwrap();
                dcp[m.strips[j].first_vortex + k] = v[7] - v[6];
            }
        }
    }
    assert!(rows.next().is_none());
    dcp
}

/// For every element line, whether it lies on a strip that is flat but for
/// round-off, where AVL's pressures from the thickness are noise and VOLAR
/// has none (T2801): the first three strips of d81's fuselage and of its
/// image.
fn noise_lines(name: &str, text: &str) -> Vec<bool> {
    let (mut surface, mut element) = (String::new(), 0);
    let mut lines = text.lines().peekable();
    let mut out = Vec::new();
    while let Some(l) = lines.next() {
        if l == "SURFACE" {
            surface = lines.peek().unwrap().trim().to_owned();
            element = 0;
        }
        let is_element = numbers(l).is_some_and(|v| v.len() == 8);
        // 32 elements along the chord, the strips from left to right.
        let strip = element / 32;
        let flat = match surface.as_str() {
            "Fuselage" => strip < 3,
            "Fuselage (YDUP)" => strip > 0,
            _ => false,
        };
        element += usize::from(is_element);
        out.push(name == "d81" && is_element && flat);
    }
    out
}

#[test]
fn every_recorded_file_line_by_line() {
    let (mut files, mut lines, mut same, mut worst) = (0, 0, 0, 0.0f64);
    let mut noisy = 0;
    for name in recorded() {
        let (m, latin1) = mesh(&name);
        let bytes = std::fs::read(workspace_root().join(format!("tests/data/cpoml/{name}.dat")));
        let bytes = bytes.unwrap();
        let want = if latin1 {
            bytes.iter().map(|&b| char::from(b)).collect()
        } else {
            String::from_utf8(bytes).unwrap()
        };
        let got = oml_text(&oml_surfaces(&m, &loads(&m, &want)).unwrap());
        assert_eq!(got.lines().count(), want.lines().count(), "{name}");
        assert!(got.ends_with('\n') && want.ends_with('\n'));
        let all: Vec<f64> = want.lines().filter_map(numbers).flatten().collect();
        let peak = |cp: bool| {
            want.lines()
                .filter_map(numbers)
                .flat_map(|v| if cp { v[6..].to_vec() } else { v[..6].to_vec() })
                .filter(|x| x.is_finite())
                .fold(1.0f64, |a, x| a.max(x.abs()))
        };
        assert!(!all.is_empty() || name == "supraf");
        let (length, pressure) = (peak(false), peak(true));
        let noise = noise_lines(&name, &want);
        noisy += noise.iter().filter(|n| **n).count();
        for (k, (g, w)) in got.lines().zip(want.lines()).enumerate() {
            let at = format!("{name}.dat, line {}", k + 1);
            lines += 1;
            same += usize::from(g == w);
            let Some(mut wv) = numbers(w) else {
                assert_eq!(g, w, "{at}");
                continue;
            };
            let gv = numbers(g).unwrap_or_else(|| panic!("{at}: {g}"));
            assert_eq!(gv.len(), wv.len(), "{at}");
            if noise[k] {
                // The load alone: the mean of the two is the noise.
                let mean = 0.5 * (wv[6] + wv[7]);
                wv[6] -= mean;
                wv[7] -= mean;
                assert_eq!(gv[6], -gv[7], "{at}");
            }
            if GLIBC_MATH {
                assert_eq!(g[..138], w[..138], "{at}");
            }
            for (c, (g, w)) in gv.iter().zip(&wv).enumerate() {
                assert_eq!(g.is_nan(), w.is_nan(), "{at}, column {}", c + 1);
                if w.is_nan() {
                    continue;
                }
                let err = (g - w).abs() / if c < 6 { length } else { pressure };
                assert!(err <= 1e-12, "{at}, column {}: {g} {w}", c + 1);
                worst = worst.max(err);
            }
        }
        files += 1;
    }
    println!("{files} files, {lines} lines, {same} the same, worst {worst:.1e}");
    assert_eq!((files, lines, noisy), (29, 19399, 192));
}

#[test]
fn a_part_of_an_airfoil_is_refused() {
    let (m, _) = mesh("part-range");
    let e = oml_surfaces(&m, &vec![0.0; m.vortices.len()]).unwrap_err();
    assert_eq!(e, PartialAirfoil);
    assert_eq!(
        e.to_string(),
        " ERROR in CPOML: implemented only for surfaces defined using full range of input \
         airfoils\n   returning without writing OML output\n"
    );
}
