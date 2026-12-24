//! T637: `volar stl --info`.
//!
//! - vanilla's text is exact (pinned below; off glibc, each number to
//!   `volar_testdata::exact_match_tol` of its quantity's size), and on every sample each line
//!   carries the library's `SolidInfo` of the solid written (count, area,
//!   volume, bounding box), in the STL's names and order.
//! - After them comes a line per section with its airfoil, `volar check
//!   --airfoils`' own words (T2585), on every sample; not for a surface
//!   left out by `--skip`.
//! - Last comes a note per pair of solids that overlap (T2563), and
//!   none for supra's wings, which only share a section.
//! - `--scale 2` multiplies every area by exactly 4, volume by 8 and bound
//!   by 2 (the sums scale exactly with a power of two).
//! - `--info` doesn't change the file, and prints nothing when no file is
//!   written.
//! - A generated prolate ellipsoid body (semi-axes 5 and 1) converges to the
//!   analytic area and volume at second order as the body's nodes and ring
//!   points double together.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_geom::loft::MeshOptions;
use volar_geom::overlap::strictly_inside;
use volar_geom::solids::{CaseSolids, case_solids};
use volar_testdata::runs_dir;

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-stlinfo-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn samples() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(runs_dir())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".avl"))
        .collect();
    names.sort();
    names
}

fn expected(name: &str) -> CaseSolids {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(name)).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
    case_solids(&file, &dir, latin1, 24)
        .unwrap()
        .with_touching_pairs_merged(&file)
}

fn run_stl(dir: &Path, name: &str, args: &[&str], out: &Path) -> (Option<Vec<u8>>, String, i32) {
    let _ = std::fs::remove_file(out);
    let o = out.display().to_string();
    let mut all = vec!["stl", name];
    all.extend_from_slice(args);
    all.extend_from_slice(&["-o", &o]);
    let r = volar(dir, &all);
    assert!(r.stdout.is_empty());
    (
        std::fs::read(out).ok(),
        text(&r.stderr),
        r.status.code().unwrap(),
    )
}

/// What an airfoil line starts with (T2585).
const AIRFOIL: &str = "volar stl: airfoil: surface ";

/// `volar check FILE --airfoils`' lines, as `volar stl` prefixes them.
fn check_airfoils(name: &str) -> Vec<String> {
    let out = volar(&runs_dir(), &["check", name, "--airfoils"]);
    text(&out.stdout)
        .lines()
        .filter_map(|l| l.strip_prefix(&format!("{name}: airfoil: ")))
        .map(|l| format!("volar stl: airfoil: {l}"))
        .collect()
}

/// One parsed info line: name, triangles, area, volume, [lo, hi].
#[derive(Debug, PartialEq)]
struct Line {
    name: String,
    triangles: usize,
    area: f64,
    volume: f64,
    bounds: [[f64; 3]; 2],
}

/// The info lines of `volar stl --info`'s stderr (those after the summary,
/// without the airfoils and the overlap notes).
fn info(err: &str) -> Vec<Line> {
    let mut lines = err.lines();
    for l in lines.by_ref() {
        if l.starts_with("volar stl: wrote ") {
            break;
        }
    }
    lines
        .filter(|l| !l.starts_with("volar stl: note: ") && !l.starts_with(AIRFOIL))
        .map(|l| {
            let rest = l.strip_prefix("volar stl: ").unwrap();
            let (name, rest) = rest.split_once(": ").unwrap();
            let parts: Vec<&str> = rest.split(", ").collect();
            assert_eq!(parts.len(), 6, "{l}");
            let (n, word) = parts[0].split_once(' ').unwrap();
            let triangles: usize = n.parse().unwrap();
            assert_eq!(
                word,
                if triangles == 1 {
                    "triangle"
                } else {
                    "triangles"
                }
            );
            let num = |p: &str, key: &str| -> f64 { p.strip_prefix(key).unwrap().parse().unwrap() };
            let range = |p: &str, axis: &str| -> (f64, f64) {
                let r = p.strip_prefix(axis).unwrap();
                let (a, b) = r.split_once(" to ").unwrap();
                (a.parse().unwrap(), b.parse().unwrap())
            };
            let (x0, x1) = range(parts[3], "x ");
            let (y0, y1) = range(parts[4], "y ");
            let (z0, z1) = range(parts[5], "z ");
            Line {
                name: name.to_string(),
                triangles,
                area: num(parts[1], "area "),
                volume: num(parts[2], "volume "),
                bounds: [[x0, y0, z0], [x1, y1, z1]],
            }
        })
        .collect()
}

#[test]
fn vanilla_exact() {
    let dir = scratch("vanilla");
    let out = dir.join("v.stl");
    let (bytes, err, code) = run_stl(&runs_dir(), "vanilla.avl", &["--info"], &out);
    assert_eq!(code, 0);
    let want = format!(
        "volar stl: skipped surface H-stab: section at line 72: section has no thickness\n\
         volar stl: skipped surface V-stab: section at line 96: section has no thickness\n\
         volar stl: wrote {}: 1 solid, 590 triangles\n\
         volar stl: Wing: 590 triangles, area 16.58116515224191, volume 0.398339163006274, \
         x -0.000004601479952246578 to 0.9994084099850742, y -5 to 5, \
         z -0.035400265309508704 to 1.0387460003713498\n\
         volar stl: airfoil: surface 1 (Wing), section 1: AFILE sd7037.dat: \
         thickness 9.24 % at 28 % of the chord, camber 3.03 % at 42 % of the chord\n\
         volar stl: airfoil: surface 1 (Wing), section 2: AFILE sd7037.dat: \
         thickness 9.24 % at 28 % of the chord, camber 3.03 % at 42 % of the chord\n\
         volar stl: airfoil: surface 2 (H-stab), section 1: no airfoil: flat\n\
         volar stl: airfoil: surface 2 (H-stab), section 2: no airfoil: flat\n\
         volar stl: airfoil: surface 3 (V-stab), section 1: no airfoil: flat\n\
         volar stl: airfoil: surface 3 (V-stab), section 2: no airfoil: flat\n",
        out.display()
    );
    match volar_testdata::exact_match_tol() {
        // glibc's libm (as on the Linux these numbers came from): exact.
        None => assert_eq!(err, want),
        // Elsewhere the geometry's sines and cosines may round apart:
        // the same text up to the numbers, each within the tolerance of
        // its quantity's size.
        Some(tol) => {
            let (got, want_lines) = (info(&err), info(&want));
            assert_eq!(err.lines().count(), want.lines().count());
            assert_eq!(
                err.lines().take(3).collect::<Vec<_>>(),
                want.lines().take(3).collect::<Vec<_>>()
            );
            let airfoils = |t: &str| -> Vec<String> {
                let lines = t.lines().filter(|l| l.starts_with(AIRFOIL));
                lines.map(str::to_string).collect()
            };
            assert_eq!(airfoils(&err), airfoils(&want));
            for (g, w) in got.iter().zip(&want_lines) {
                assert_eq!((&g.name, g.triangles), (&w.name, w.triangles));
                assert!((g.area - w.area).abs() <= tol * w.area, "{g:?}");
                assert!((g.volume - w.volume).abs() <= tol * w.volume, "{g:?}");
                let peak = w
                    .bounds
                    .iter()
                    .flatten()
                    .fold(0.0f64, |m, x| m.max(x.abs()));
                for (a, b) in g.bounds.iter().flatten().zip(w.bounds.iter().flatten()) {
                    assert!((a - b).abs() <= tol * peak, "{g:?}");
                }
            }
        }
    }
    // The file is the one written without --info.
    let (plain, _, _) = run_stl(&runs_dir(), "vanilla.avl", &[], &out);
    assert_eq!(bytes, plain);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn every_sample_is_the_librarys() {
    let dir = scratch("all");
    let out = dir.join("a.stl");
    let (mut solids, mut sections) = (0, 0);
    for name in samples() {
        let c = expected(&name);
        let (bytes, err, code) = run_stl(&runs_dir(), &name, &["--info"], &out);
        let (plain, plain_err, plain_code) = run_stl(&runs_dir(), &name, &[], &out);
        assert_eq!((&bytes, code), (&plain, plain_code), "{name}");
        if c.solids.is_empty() {
            // Nothing written: no info.
            assert_eq!(err, plain_err, "{name}");
            continue;
        }
        assert!(err.starts_with(&plain_err), "{name}");
        // Between the solids and the notes, the airfoils in one block.
        let after = &err[plain_err.len()..];
        let airfoils: Vec<&str> = after
            .lines()
            .skip(c.solids.len())
            .take_while(|l| !l.starts_with("volar stl: note: "))
            .collect();
        assert_eq!(airfoils, check_airfoils(&name), "{name}");
        sections += airfoils.len();
        let got = info(&err);
        let names = c.stl_solids();
        assert_eq!(got.len(), c.solids.len(), "{name}");
        for ((g, s), n) in got.iter().zip(&c.solids).zip(&names) {
            let i = s.info();
            let want = Line {
                name: n.name.clone(),
                triangles: i.triangles,
                area: i.area,
                volume: i.volume,
                bounds: i.bounds.unwrap(),
            };
            assert_eq!(g, &want, "{name}");
            assert!(g.volume > 0.0 && g.area > 0.0, "{name} {}", g.name);
            solids += 1;
        }

        // Twice the size: areas 4x, volumes 8x, bounds 2x, exactly.
        let (_, err2, code2) = run_stl(&runs_dir(), &name, &["--info", "--scale", "2"], &out);
        assert_eq!(code2, 0, "{name}");
        for (g2, g) in info(&err2).iter().zip(&got) {
            assert_eq!(g2.triangles, g.triangles, "{name}");
            assert_eq!(g2.area, 4.0 * g.area, "{name} {}", g.name);
            assert_eq!(g2.volume, 8.0 * g.volume, "{name} {}", g.name);
            assert_eq!(g2.bounds, g.bounds.map(|p| p.map(|x| 2.0 * x)), "{name}");
        }
    }
    assert_eq!((solids, sections), (46, 360));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Writes a prolate ellipsoid body (x from 0 to 10, radius 1) with `nodes`
/// cosine-spaced nodes, meshes it at `points` around, and returns the
/// relative errors of its area and volume.
fn ellipsoid_errors(dir: &Path, nodes: usize, points: usize) -> (f64, f64) {
    let (a, b) = (5.0f64, 1.0f64);
    let m = 161;
    let mut shape = String::from("Ellipse\n");
    let pt = |i: usize, sign: f64| {
        let t = std::f64::consts::PI * i as f64 / (m - 1) as f64;
        format!("{:.15} {:.15}\n", a * (1.0 + t.cos()), sign * b * t.sin())
    };
    for i in 0..m {
        shape += &pt(i, 1.0);
    }
    for i in (0..m - 1).rev() {
        shape += &pt(i, -1.0);
    }
    std::fs::write(dir.join("ell.dat"), shape).unwrap();
    std::fs::write(
        dir.join("e.avl"),
        format!(
            "Ellipsoid\n0.0\n0 0 0.0\n1.0 1.0 1.0\n0.0 0.0 0.0\nBODY\nEll\n{nodes} 1.0\nBFIL\nell.dat\n"
        ),
    )
    .unwrap();
    let p = points.to_string();
    let out = dir.join("e.stl");
    let (_, err, code) = run_stl(dir, "e.avl", &["--info", "--body-points", &p], &out);
    assert_eq!(code, 0, "{err}");
    let got = info(&err);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].name, "Ell");
    let e = (1.0 - b * b / (a * a)).sqrt();
    let volume = 4.0 / 3.0 * std::f64::consts::PI * a * b * b;
    let area = 2.0 * std::f64::consts::PI * b * b * (1.0 + a / (b * e) * e.asin());
    // The bounding box: the nose and tail on the axis, the widest ring
    // within the radius.
    let [lo, hi] = got[0].bounds;
    assert!(
        (lo[0] - 0.0).abs() < 1e-9 && (hi[0] - 10.0).abs() < 1e-9,
        "{lo:?} {hi:?}"
    );
    assert!(hi[1] <= 1.0 + 1e-9 && lo[1] >= -1.0 - 1e-9, "{lo:?} {hi:?}");
    (
        (got[0].area - area) / area,
        (got[0].volume - volume) / volume,
    )
}

#[test]
fn ellipsoid_converges_at_second_order() {
    let dir = scratch("ellipsoid");
    let errors: Vec<(f64, f64)> = [(10, 12), (20, 24), (40, 48), (80, 96)]
        .iter()
        .map(|&(n, p)| ellipsoid_errors(&dir, n, p))
        .collect();
    for (k, w) in errors.windows(2).enumerate() {
        let (ra, rv) = (w[0].0 / w[1].0, w[0].1 / w[1].1);
        // Inscribed polyhedra: always below the analytic values.
        assert!(w[1].0 < 0.0 && w[1].1 < 0.0, "{errors:?}");
        assert!(
            (3.5..4.5).contains(&ra),
            "area ratio {ra} at step {k}: {errors:?}"
        );
        assert!(
            (3.5..4.5).contains(&rv),
            "volume ratio {rv} at step {k}: {errors:?}"
        );
    }
    // At 80 nodes and 96 points both are within 0.12 %.
    let last = errors[3];
    assert!(last.0.abs() < 1.2e-3 && last.1.abs() < 1.2e-3, "{last:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T2563: the pairs of solids that overlap, by the notes on stderr.
fn overlaps(name: &str, args: &[&str]) -> Vec<(String, String)> {
    let dir = scratch(&format!("over-{name}"));
    let out = dir.join("s.stl");
    let (_, err, code) = run_stl(&runs_dir(), name, args, &out);
    assert_eq!(code, 0, "{name}: {err}");
    std::fs::remove_dir_all(&dir).unwrap();
    let notes: Vec<&str> = err
        .lines()
        .skip_while(|l| !l.starts_with("volar stl: note: "))
        .collect();
    notes
        .iter()
        .map(|l| {
            let pair = l
                .strip_prefix("volar stl: note: ")
                .and_then(|l| l.strip_suffix(" overlap"))
                .unwrap();
            let (a, b) = pair.split_once(" and ").unwrap();
            (a.to_string(), b.to_string())
        })
        .collect()
}

/// The pairs where a grid point of the shared part of their boxes is
/// strictly inside both: found by counting points, not by triangles.
fn overlaps_by_points(c: &CaseSolids) -> Vec<(String, String)> {
    let names = c.stl_solids();
    let mut out = Vec::new();
    for i in 0..c.solids.len() {
        for j in i + 1..c.solids.len() {
            let [a, b] = [i, j].map(|k| c.solids[k].info().bounds.unwrap());
            let lo: [f64; 3] = std::array::from_fn(|k| a[0][k].max(b[0][k]));
            let hi: [f64; 3] = std::array::from_fn(|k| a[1][k].min(b[1][k]));
            if (0..3).any(|k| lo[k] >= hi[k]) {
                continue;
            }
            const N: usize = 16;
            let hit = (0..N * N * N).any(|m| {
                let at = [m % N, m / N % N, m / N / N];
                let p = std::array::from_fn(|k| {
                    lo[k] + (hi[k] - lo[k]) * (at[k] as f64 + 0.5) / N as f64
                });
                [i, j]
                    .iter()
                    .all(|&k| strictly_inside(p, &c.solids[k].triangles))
            });
            if hit {
                out.push((names[i].name.clone(), names[j].name.clone()));
            }
        }
    }
    out
}

#[test]
fn overlapping_solids_are_named() {
    let pairs = |v: &[(&str, &str)]| -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    };
    let flat = ["--info", "--flat-thickness", "0.12"];
    assert_eq!(
        overlaps("b737.avl", &flat),
        pairs(&[
            ("Wing", "Fuselage_V_Bottom"),
            ("Wing", "Fuselage_V_Top"),
            ("Wing_YDUP", "Fuselage_V_Bottom"),
            ("Wing_YDUP", "Fuselage_V_Top"),
            ("Stab", "Fin"),
            ("Stab", "Fuselage_V_Top"),
            ("Fuselage_H", "Fuselage_V_Bottom"),
            ("Fuselage_H", "Fuselage_V_Top"),
        ])
    );
    assert_eq!(overlaps("plane.avl", &flat), pairs(&[("STAB", "FIN")]));
    assert_eq!(overlaps("bd.avl", &flat), []);
    // Without --info nothing is said.
    assert_eq!(overlaps("plane.avl", &flat[1..]), []);
    // Every pair whose insides share a grid point is named.
    for name in ["b737.avl", "plane.avl", "bd.avl"] {
        let dir = runs_dir();
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let file = volar_geom::input::load_avl_bytes(&bytes, &dir).unwrap();
        let options = MeshOptions {
            flat_thickness: Some(0.12),
            ..MeshOptions::default()
        };
        let c = case_solids(&file, &dir, false, 24)
            .unwrap()
            .with_flat_thickness(&file, &dir, false, &options)
            .unwrap()
            .with_touching_pairs_merged(&file);
        let named = overlaps(name, &flat);
        let found = overlaps_by_points(&c);
        assert_eq!(found.is_empty(), name == "bd.avl", "{name}: {found:?}");
        for p in found {
            assert!(named.contains(&p), "{name}: {p:?}");
        }
    }
    // No sample's own solids overlap; supra's wings share a section.
    for name in samples() {
        if !expected(&name).solids.is_empty() {
            assert_eq!(overlaps(&name, &["--info"]), [], "{name}");
        }
    }
}

/// T2585: asondnaca's airfoils, from a file and from a NACA number; the
/// tail's go when `--skip` leaves it out, in any case of the name.
#[test]
fn asondnaca_airfoils_exact() {
    let dir = scratch("airfoils");
    let out = dir.join("a.stl");
    let wing = "AFILE sd7037.dat: thickness 9.24 % at 28 % of the chord, \
                camber 3.03 % at 42 % of the chord";
    let tail = "NACA 2412: thickness 12.00 % at 30 % of the chord, \
                camber 2.00 % at 40 % of the chord";
    let lines = |surface: usize, name: &str, sections: usize, words: &str| -> Vec<String> {
        (1..=sections)
            .map(|k| format!("{AIRFOIL}{surface} ({name}), section {k}: {words}"))
            .collect()
    };
    let (wing, tail) = (lines(1, "Wing", 3, wing), lines(2, "Tail", 2, tail));
    for (args, want) in [
        (&["--info"][..], [wing.clone(), tail].concat()),
        (&["--info", "--skip", " tAIL "], wing),
        (&[], vec![]),
    ] {
        let (_, err, code) = run_stl(&runs_dir(), "asondnaca.avl", args, &out);
        assert_eq!(code, 0, "{err}");
        let got: Vec<&str> = err.lines().filter(|l| l.contains("airfoil: ")).collect();
        assert_eq!(got, want, "{args:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
