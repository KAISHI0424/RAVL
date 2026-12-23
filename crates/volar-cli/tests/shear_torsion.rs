//! T2668: `volar shear --torsion [--at X/C]`: each station's torsional
//! moment about the elastic axis.
//!
//! - plane, b737, vanilla, testcdcl-section (`CDCL` drag) and test.avl with
//!   section polars (their moments too), at four chord fractions: every
//!   station's torsion equals the moment, along the axis there, of `volar
//!   loads --per-strip --at --couples`' strips further out and half of the
//!   station's own (1e-10 of the surface's largest strip moment and force
//!   times chord), the root's of all of them; the tip's is zero.
//! - The text's fourth column is the JSON's value as G14.6 prints it, and
//!   the text without it is `volar shear`'s byte for byte.
//! - Without `--torsion` no torsion in the JSON; `--at` alone, `--mrf` or a
//!   fraction that is no number: exit code 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_geom::mesh::Mesh;
use volar_io::fortran_fmt::fortran_g;
use volar_testdata::{runs_dir, workspace_root};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    String::from_utf8(out.stdout).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("volar-torsion-{tag}-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, d.join(p.file_name().unwrap())).unwrap();
        }
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// One strip of `volar loads --per-strip`: its point, force and moment.
struct Row {
    point: V3,
    force: V3,
    moment: V3,
}

/// The moment of `rows` (each times its weight) about `about`, along `e`.
fn moment_along<'a>(rows: impl Iterator<Item = (&'a Row, f64)>, about: V3, e: V3) -> f64 {
    let size = dot(e, e).sqrt();
    rows.map(|(r, w)| {
        let arm = cross(sub(r.point, about), r.force);
        w * dot([0, 1, 2].map(|i| arm[i] + r.moment[i]), e) / size
    })
    .sum()
}

fn mesh_of(dir: &Path, avl: &str) -> Mesh {
    let path = dir.join(avl);
    let case = volar_io::case::load(&path).unwrap();
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    Mesh::from_avl(&case.avl, dir, latin1).unwrap()
}

#[test]
fn torsion_is_the_outboard_strips_moment() {
    let d = scratch("loads");
    let polars = ["--polars", "test.polars"];
    let mut nonzero = 0;
    for (avl, more) in [
        ("plane.avl", &[][..]),
        ("b737.avl", &[]),
        ("vanilla.avl", &[]),
        ("testcdcl-section.avl", &[]),
        ("test.avl", &polars),
    ] {
        let mesh = mesh_of(&d, avl);
        for at in ["0.25", "0.4", "0", "1"] {
            let x: f64 = at.parse().unwrap();
            let couples: &[&str] = if more.is_empty() { &[] } else { &["--couples"] };
            let csv = stdout(
                &d,
                &[
                    &["loads", avl, "--per-strip", "--at", at][..],
                    more,
                    couples,
                ]
                .concat(),
            );
            let rows: Vec<Row> = csv
                .lines()
                .filter(|l| l.starts_with("strip,"))
                .enumerate()
                .map(|(j, l)| {
                    let v: Vec<f64> = l.split(',').skip(2).map(|x| x.parse().unwrap()).collect();
                    assert_eq!(v[0], j as f64, "the strips in the mesh's order");
                    let three = |k: usize| [v[k], v[k + 1], v[k + 2]];
                    Row {
                        point: three(1),
                        force: three(4),
                        moment: three(7),
                    }
                })
                .collect();
            assert_eq!(rows.len(), mesh.strips.len());
            let json: Value = serde_json::from_str(&stdout(
                &d,
                &[&["shear", avl, "--json", "--torsion", "--at", at][..], more].concat(),
            ))
            .unwrap();
            let case = &json["cases"][0];
            let unit = case["Sref"].as_f64().unwrap() * case["Bref"].as_f64().unwrap();
            let surfaces = case["surfaces"].as_array().unwrap();
            assert_eq!(surfaces.len(), mesh.surfaces.len());
            for (n, surface) in surfaces.iter().enumerate() {
                let got: Vec<f64> = surface["stations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s["torsion"].as_f64().unwrap() * unit)
                    .collect();
                let range = mesh.surface_strips(n);
                assert_eq!(got.len(), range.len() + 2);
                assert_eq!(got[got.len() - 1], 0.0, "the tip");
                let size = range
                    .clone()
                    .map(|j| {
                        let f = dot(rows[j].force, rows[j].force).sqrt();
                        let m = dot(rows[j].moment, rows[j].moment).sqrt();
                        m + f * mesh.strips[j].chord
                    })
                    .sum::<f64>();
                let edges = |j: usize| {
                    let s = &mesh.strips[j];
                    let edge = |le: volar_geom::Vec3, c: f64| [le.x + x * c, le.y, le.z];
                    (
                        edge(s.le_left, s.chord_left),
                        edge(s.le_right, s.chord_right),
                    )
                };
                for (k, j) in range.clone().enumerate() {
                    let (l, r) = edges(j);
                    let out = (j..range.end).map(|i| (&rows[i], if i == j { 0.5 } else { 1.0 }));
                    let want = moment_along(out, rows[j].point, sub(r, l));
                    assert!(
                        (got[k + 1] - want).abs() <= 1e-10 * size,
                        "{avl} at {at}, surface {n}, strip {j}: {:e} against {want:e}",
                        got[k + 1]
                    );
                    nonzero += usize::from(want.abs() > 1e-4 * size);
                }
                // The root: every strip, about the inboard edge.
                let (l, r) = edges(range.start);
                let root = if mesh.surfaces[n].reflected { r } else { l };
                let all = range.clone().map(|i| (&rows[i], 1.0));
                let want = moment_along(all, root, sub(r, l));
                assert!(
                    (got[0] - want).abs() <= 1e-10 * size,
                    "{avl} at {at}, surface {n}, root: {:e} against {want:e}",
                    got[0]
                );
            }
        }
    }
    assert!(nonzero > 500, "{nonzero}");
}

#[test]
fn the_text_has_the_jsons_numbers() {
    let d = scratch("text");
    for avl in ["plane.avl", "b737.avl"] {
        let plain = stdout(&d, &["shear", avl]);
        let text = stdout(&d, &["shear", avl, "--torsion"]);
        // 0.25 is the default.
        let quarter = ["shear", avl, "--torsion", "--at", "0.25"];
        assert_eq!(text, stdout(&d, &quarter));
        let json: Value =
            serde_json::from_str(&stdout(&d, &["shear", avl, "--torsion", "--json"])).unwrap();
        let mut want = json["cases"][0]["surfaces"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["stations"].as_array().unwrap())
            .map(|s| s["torsion"].as_f64().unwrap());
        let mut stripped = String::new();
        for (l, p) in text.lines().zip(plain.lines()) {
            let more = l.strip_prefix(p).unwrap();
            stripped += p;
            stripped.push('\n');
            if p.starts_with("   2Y/Bref") {
                assert_eq!(more, "   T/(q*Bref*Sref)");
            } else if !more.is_empty() {
                let t = want.next().unwrap();
                assert_eq!(more, format!("   {}", fortran_g(t, 14, 6)));
            }
        }
        assert_eq!(want.next(), None);
        assert_eq!(stripped, plain);
        // Without the option the JSON has no torsion, the rest unchanged.
        let mut with = json;
        for s in with["cases"][0]["surfaces"].as_array_mut().unwrap() {
            for x in s["stations"].as_array_mut().unwrap() {
                x.as_object_mut().unwrap().remove("torsion").unwrap();
            }
        }
        let without: Value = serde_json::from_str(&stdout(&d, &["shear", avl, "--json"])).unwrap();
        assert_eq!(with, without);
    }
}

#[test]
fn refused_options() {
    let d = scratch("refused");
    for (more, message) in [
        (&["--at", "0.4"][..], "--torsion"),
        (&["--torsion", "--at", "nan"], "nan"),
        (&["--torsion", "--at", "mid"], "mid"),
        (&["--torsion", "--mrf", "x.mrf"], "--mrf"),
    ] {
        let out = volar(&d, &[&["shear", "plane.avl"], more].concat());
        assert_eq!(out.status.code(), Some(2), "{more:?}");
        assert!(out.stdout.is_empty());
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(err.contains(message), "{more:?}: {err}");
        assert!(!d.join("x.mrf").exists());
    }
}
