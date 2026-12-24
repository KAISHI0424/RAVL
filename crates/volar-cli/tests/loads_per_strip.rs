//! T2664: `volar loads --per-strip` sums the loads strip by strip.
//!
//! On test.avl with section polars (with and without `--couples`), plane
//! and bd (bodies), at a dynamic pressure of 551.25:
//!
//! - one `strip` row per strip, in the order the per-vortex rows first name
//!   them, at the strip's quarter-chord point (a viscous row's own point
//!   where there is one); its force and moment are the strip's per-vortex
//!   rows summed (1e-12 of the largest), the couples in the moment;
//! - the `body` rows are the per-vortex file's, bit for bit, moment 0;
//! - all rows together give `--resultant`'s total force and moment (1e-9);
//! - `--json` holds the CSV's rows, the numbers bit for bit;
//! - without the option the output is as before (no `strip` row).

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use volar_testdata::{runs_dir, workspace_root};

const HEADER: &str = "kind,surface_or_body,strip_or_segment,x,y,z,fx,fy,fz,mx,my,mz";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-loads-strip-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for e in std::fs::read_dir(runs_dir()).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if ["test.avl", "plane.", "bd."]
            .iter()
            .any(|s| name.starts_with(s))
            || name.ends_with(".dat")
        {
            std::fs::copy(&p, d.join(name)).unwrap();
        }
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(["loads", "--q", "551.25", "-q"])
        .args(args)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {err}");
    String::from_utf8(out.stdout).unwrap()
}

/// One row: kind, the two indices and the numbers after them.
type Row = (String, usize, usize, Vec<f64>);

/// The rows of `csv`, whose numbers start at column `from`.
fn rows(csv: &str, from: usize) -> Vec<Row> {
    csv.lines()
        .skip(1)
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            (
                f[0].to_string(),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[from..].iter().map(|x| x.parse().unwrap()).collect(),
            )
        })
        .collect()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn three(v: &[f64]) -> [f64; 3] {
    v.try_into().unwrap()
}

/// `rows`' force and moment about `about`, each `(point, force, moment)`.
fn total(rows: &[([f64; 3], [f64; 3], [f64; 3])], about: [f64; 3]) -> [f64; 6] {
    let mut t = [0.0; 6];
    for (p, f, m) in rows {
        let r = [p[0] - about[0], p[1] - about[1], p[2] - about[2]];
        let c = cross(r, *f);
        for i in 0..3 {
            t[i] += f[i];
            t[i + 3] += c[i] + m[i];
        }
    }
    t
}

/// A per-vortex row as (point, force, moment): a couple's three numbers
/// are its moment.
fn wrench(r: &Row) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let (p, f) = (three(&r.3[..3]), three(&r.3[3..]));
    if r.0 == "couple" {
        (p, [0.0; 3], f)
    } else {
        (p, f, [0.0; 3])
    }
}

#[test]
fn strips_sum_their_loads() {
    let d = scratch("sums");
    let polars = ["test.avl", "--polars", "test.polars"];
    let couples = ["test.avl", "--polars", "test.polars", "--couples"];
    for (args, strips, bodies) in [
        (&polars[..], 41, false),
        (&couples, 41, false),
        (&["plane.avl"], 56, false),
        (&["bd.avl", "--case", "3"], 83, true),
    ] {
        let each = rows(&stdout(&d, args), 4);
        let csv = stdout(&d, &[args, &["--per-strip"]].concat());
        assert_eq!(csv.lines().next(), Some(HEADER));
        let got = rows(&csv, 3);
        let by_strip: Vec<&Row> = got.iter().filter(|r| r.0 == "strip").collect();
        // The strips in the per-vortex file's order.
        let mut order: Vec<(usize, usize)> = Vec::new();
        for r in each.iter().filter(|r| r.0 == "surface") {
            if order.last() != Some(&(r.1, r.2)) {
                order.push((r.1, r.2));
            }
        }
        let named: Vec<(usize, usize)> = by_strip.iter().map(|r| (r.1, r.2)).collect();
        assert_eq!(named, order, "{args:?}");
        assert_eq!(named.len(), strips, "{args:?}");
        let largest = |from: usize| {
            by_strip
                .iter()
                .flat_map(|r| r.3[from..from + 3].iter())
                .fold(0.0_f64, |m, x| m.max(x.abs()))
        };
        let (f_max, m_max) = (largest(3), largest(6));
        assert!(f_max > 0.0 && m_max > 0.0);
        for r in &by_strip {
            let own: Vec<_> = each
                .iter()
                .filter(|e| e.0 != "body" && e.2 == r.2)
                .collect();
            if let Some(v) = own.iter().find(|e| e.0 != "surface") {
                assert_eq!(v.3[..3], r.3[..3], "{args:?} strip {}", r.2);
            }
            let own: Vec<_> = own.into_iter().map(wrench).collect();
            let want = total(&own, three(&r.3[..3]));
            for i in 0..3 {
                assert!(
                    (r.3[3 + i] - want[i]).abs() <= 1e-12 * f_max,
                    "{args:?} strip {}: force {i}",
                    r.2
                );
                assert!(
                    (r.3[6 + i] - want[3 + i]).abs() <= 1e-12 * m_max,
                    "{args:?} strip {}: moment {i}",
                    r.2
                );
            }
        }
        // The bodies' rows as they are.
        let body = |r: &&Row| r.0 == "body";
        let (a, b): (Vec<_>, Vec<_>) = (
            each.iter().filter(body).collect(),
            got.iter().filter(body).collect(),
        );
        assert_eq!(!a.is_empty(), bodies, "{args:?}");
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert_eq!((a.1, a.2, &a.3[..]), (b.1, b.2, &b.3[..6]));
            assert_eq!(b.3[6..], [0.0; 3]);
        }
        assert_eq!(by_strip.len() + b.len(), got.len());
        // Together, `--resultant`'s total.
        let json: Value = serde_json::from_str(&stdout(
            &d,
            &[args, &["--per-strip", "--resultant", "--json"]].concat(),
        ))
        .unwrap();
        let sum = &json["resultant"]["total"];
        let vector = |v: &Value| -> [f64; 3] { std::array::from_fn(|i| v[i].as_f64().unwrap()) };
        let solved: Value = {
            let case = if bodies { "3" } else { "1" };
            let out = Command::cargo_bin("volar")
                .unwrap()
                .current_dir(&d)
                .args(["solve", args[0], "--case", case, "--json", "-q"])
                .output()
                .unwrap();
            serde_json::from_slice(&out.stdout).unwrap()
        };
        let about = vector(&solved["cases"][0]["reference"]["xyz"]);
        let all: Vec<_> = got
            .iter()
            .map(|r| (three(&r.3[..3]), three(&r.3[3..6]), three(&r.3[6..])))
            .collect();
        let t = total(&all, about);
        let (f, m) = (vector(&sum["force"]), vector(&sum["moment"]));
        // Without `--couples` the total has the couples the rows leave out.
        let left_out = args.len() == 3;
        let size = f.iter().fold(0.0_f64, |a, x| a.max(x.abs()));
        for i in 0..3 {
            assert!((t[i] - f[i]).abs() <= 1e-9 * size, "{args:?}: force {i}");
            if !(left_out && args[0] == "test.avl") {
                assert!(
                    (t[3 + i] - m[i]).abs() <= 1e-9 * size,
                    "{args:?}: moment {i}: {} {}",
                    t[3 + i],
                    m[i]
                );
            }
        }
        if left_out && args[0] == "test.avl" {
            assert!((t[4] - m[1]).abs() > 1e-3 * size);
        }
        // The JSON holds the CSV's rows.
        let loads = json["loads"].as_array().unwrap();
        assert_eq!(loads.len(), got.len());
        for (l, r) in loads.iter().zip(&got) {
            assert_eq!(l["kind"], r.0.as_str());
            assert_eq!(l["surface_or_body"], r.1);
            assert_eq!(l["strip_or_segment"], r.2);
            assert!(l.get("vortex").is_none());
            for (key, at) in [("point", 0), ("force", 3), ("moment", 6)] {
                let v = vector(&l[key]).map(f64::to_bits);
                assert_eq!(v, three(&r.3[at..at + 3]).map(f64::to_bits), "{key}");
            }
        }
    }
}

/// T2666: `--at` moves the points and moments, 0.25 is the default bit for
/// bit, and what is no number, or no `--per-strip`, is refused (exit 2).
#[test]
fn moments_about_another_chord_fraction() {
    let d = scratch("at");
    let args = ["test.avl", "--polars", "test.polars", "--couples"];
    let run = |more: &[&str]| stdout(&d, &[&args[..], more].concat());
    let quarter = run(&["--per-strip"]);
    assert_eq!(run(&["--per-strip", "--at", "0.25"]), quarter);
    let quarter = rows(&quarter, 3);
    let edge = rows(&run(&["--per-strip", "--at", "0"]), 3);
    for at in ["0", "0.4", "1", "-0.5"] {
        let got = rows(&run(&["--per-strip", "--at", at]), 3);
        let f: f64 = at.parse().unwrap();
        assert_eq!(got.len(), quarter.len());
        let size = quarter
            .iter()
            .flat_map(|r| r.3[3..].iter())
            .fold(0.0_f64, |a, x| a.max(x.abs()));
        for ((a, b), e) in got.iter().zip(&quarter).zip(&edge) {
            assert_eq!((&a.0, a.1, a.2), (&b.0, b.1, b.2));
            assert_eq!((a.3[1..6]).to_vec(), b.3[1..6].to_vec(), "{at}");
            // From the leading edge and the quarter chord, the chord.
            let chord = 4.0 * (b.3[0] - e.3[0]);
            assert!((a.3[0] - (e.3[0] + f * chord)).abs() <= 1e-12 * chord.max(1.0));
            let step = a.3[0] - b.3[0];
            assert!((a.3[6] - b.3[6]).abs() <= 1e-12 * size);
            assert!((a.3[7] - (b.3[7] + step * b.3[5])).abs() <= 1e-12 * size);
            assert!((a.3[8] - (b.3[8] - step * b.3[4])).abs() <= 1e-12 * size);
        }
        assert!(
            got.iter()
                .zip(&quarter)
                .any(|(a, b)| (a.3[7] - b.3[7]).abs() > 1e-3 * size)
        );
    }
    for (more, message) in [
        (&["--per-strip", "--at", "nan"][..], "nan"),
        (&["--per-strip", "--at", "inf"], "inf"),
        (&["--per-strip", "--at", "tip"], "tip"),
        (&["--at", "0.4"], "--per-strip"),
    ] {
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&d)
            .arg("loads")
            .args(args)
            .args(more)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2), "{more:?}");
        assert!(out.stdout.is_empty());
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(err.contains(message), "{more:?}: {err}");
    }
}
