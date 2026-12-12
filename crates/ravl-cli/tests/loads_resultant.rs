//! T1164: `ravl loads --resultant` prints on stderr, for each kind of load
//! present (surface, viscous, body) and then in all, the summed force and
//! its moment about the run case's reference point.
//!
//! - test.avl with tests/data/polars' test.run and test.polars (trimmed):
//!   the total force over Sref equals minus `ravl solve --polars --json`'s
//!   CX and CZ and plus its CY (geometry axes against AVL's body axes: a
//!   half turn about y reverses x and z) to 1e-12 of the largest; every line's numbers
//!   equal the sums of the CSV's loads (parsed back) bit for bit, and the
//!   kinds' lines add up to the total line to 1e-12 of its largest term
//!   (acceptance adjusted: the numbers are printed in full precision, so
//!   "the printed digits" are the sums themselves).
//! - bd (body loads): a body line, and the kinds add up to the total.
//! - Without the flag the stderr has no such lines and the stdout is the
//!   same byte for byte.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_aero::loads::{Load, read_csv};
use ravl_testdata::{runs_dir, workspace_root};

fn ravl(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("ravl")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn scratch() -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-loads-resultant-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for f in ["test.avl", "sd7037.dat"] {
        std::fs::copy(runs_dir().join(f), d.join(f)).unwrap();
    }
    let data = workspace_root().join("tests/data/polars");
    for f in ["test.run", "test.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// One resultant line: (kind, force, moment).
type Line = (String, [f64; 3], [f64; 3]);

/// Each resultant line of `stderr`.
fn lines(stderr: &str) -> Vec<Line> {
    stderr
        .lines()
        .filter_map(|l| l.strip_prefix("ravl loads: case 1: "))
        .map(|l| {
            let w: Vec<&str> = l.split(' ').collect();
            assert_eq!(w.len(), 9, "{l}");
            assert_eq!((w[1], w[5]), ("force", "moment"), "{l}");
            let n = |i: usize| w[i].parse::<f64>().unwrap();
            (w[0].to_string(), [n(2), n(3), n(4)], [n(6), n(7), n(8)])
        })
        .collect()
}

/// The loads of `csv` of kind `kind` (all with `None`) summed as the
/// command sums them, about `about`.
fn sums(csv: &str, kind: Option<&str>, about: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for l in read_csv(csv).unwrap() {
        let (k, p, g) = match l {
            Load::Surface(e) => ("surface", e.point, e.force),
            Load::Viscous(v) => ("viscous", v.point, v.force),
            Load::Body(b) => ("body", b.point, b.force),
        };
        if kind.is_some_and(|want| want != k) {
            continue;
        }
        let r = [p.x - about[0], p.y - about[1], p.z - about[2]];
        let g = [g.x, g.y, g.z];
        for i in 0..3 {
            f[i] += g[i];
        }
        m[0] += r[1] * g[2] - r[2] * g[1];
        m[1] += r[2] * g[0] - r[0] * g[2];
        m[2] += r[0] * g[1] - r[1] * g[0];
    }
    (f, m)
}

/// Runs `ravl loads` with and without `--resultant`: the resultant lines,
/// the CSV; checks the stdout is the same and the plain stderr has none.
fn run(dir: &Path, args: &[&str]) -> (Vec<Line>, String) {
    let plain = ravl(dir, args);
    assert_eq!(plain.status.code(), Some(0), "{}", text(&plain.stderr));
    let out = ravl(dir, &[args, &["--resultant"]].concat());
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(out.stdout, plain.stdout);
    assert!(lines(&text(&plain.stderr)).is_empty());
    let extra: Vec<String> = text(&out.stderr)
        .lines()
        .filter(|l| !text(&plain.stderr).lines().any(|p| p == *l))
        .map(String::from)
        .collect();
    let found = lines(&text(&out.stderr));
    assert_eq!(extra.len(), found.len(), "{extra:?}");
    (found, text(&out.stdout))
}

/// The kinds' lines add up to the total line.
fn kinds_add_up(found: &[Line]) {
    let (total, kinds) = found.split_last().unwrap();
    assert_eq!(total.0, "total");
    let peak = total
        .1
        .iter()
        .chain(&total.2)
        .fold(0.0_f64, |a, x| a.max(x.abs()));
    for i in 0..3 {
        let f: f64 = kinds.iter().map(|k| k.1[i]).sum();
        let m: f64 = kinds.iter().map(|k| k.2[i]).sum();
        assert!((f - total.1[i]).abs() <= 1e-12 * peak, "force {i}");
        assert!((m - total.2[i]).abs() <= 1e-12 * peak, "moment {i}");
    }
}

#[test]
fn polar_loads_add_up_to_the_totals() {
    let d = scratch();
    let (found, csv) = run(&d, &["loads", "test.avl", "--polars", "test.polars"]);
    let kinds: Vec<&str> = found.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(kinds, ["surface", "viscous", "total"]);
    let solved: serde_json::Value = serde_json::from_slice(
        &ravl(
            &d,
            &[
                "solve",
                "test.avl",
                "--polars",
                "test.polars",
                "--json",
                "-q",
            ],
        )
        .stdout,
    )
    .unwrap();
    let case = &solved["cases"][0];
    let about: Vec<f64> = case["reference"]["xyz"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let about = [about[0], about[1], about[2]];
    for (kind, f, m) in &found {
        let want = sums(&csv, (kind != "total").then_some(kind.as_str()), about);
        assert_eq!((*f, *m), want, "{kind}");
    }
    kinds_add_up(&found);
    let sref = case["reference"]["Sref"].as_f64().unwrap();
    let total = found.last().unwrap().1;
    let c = |k: &str| case["totals"][k].as_f64().unwrap();
    let want = [-c("CX"), c("CY"), -c("CZ")];
    let peak = want.iter().fold(0.0_f64, |a, x| a.max(x.abs()));
    for i in 0..3 {
        assert!(
            (total[i] / sref - want[i]).abs() <= 1e-12 * peak,
            "{i}: {} against {}",
            total[i] / sref,
            want[i]
        );
    }
}

#[test]
fn body_loads_have_their_line() {
    // In the sample folder itself: bd's bodies come from files beside it,
    // and the command writes nothing there.
    let (found, _) = run(&runs_dir(), &["loads", "bd.avl"]);
    let kinds: Vec<&str> = found.iter().map(|l| l.0.as_str()).collect();
    assert!(kinds.contains(&"body"), "{kinds:?}");
    assert_eq!(kinds.last(), Some(&"total"));
    kinds_add_up(&found);
}
