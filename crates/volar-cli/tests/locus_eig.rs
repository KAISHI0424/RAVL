//! T3141: `volar locus --eig FILE` writes the rows as AVL's eigenvalue file,
//! a run case per row.
//!
//! - `read_eig_file` (AVL's `EIGINP`) gives every root of every row back, in
//!   the table's columns, at the file's 8 digits; the title and what the run
//!   cases are in the header; stdout as without the option.
//! - AVL itself read such a file: the plus signs its MODE plot drew stand at
//!   the roots, 25 run cases of the 27 (`tests/data/locus-eig`).
//! - More rows than AVL's 25 run cases: a note on stderr, not with `-q`.
//! - An existing file is refused before any work, replaced with `--force`.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use serde_json::Value;
use volar_dyn::eigen::{Eigenvalue, read_eig_file};
use volar_testdata::{doc_text, runs_dir, workspace_root};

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

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-locus-eig-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Each row's roots from `volar locus --json`, in the columns' order.
fn rows(v: &Value) -> Vec<Vec<Eigenvalue>> {
    let columns: Vec<&str> = v["columns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect();
    let series = |c: &str| v["series"][c].as_array().unwrap();
    let count = series(columns[0]).len();
    let row = |k: usize| {
        columns[1..]
            .chunks(2)
            .filter_map(|c| {
                Some(Eigenvalue {
                    re: series(c[0])[k].as_f64()?,
                    im: series(c[1])[k].as_f64()?,
                })
            })
            .collect()
    };
    (0..count).map(row).collect()
}

#[test]
fn every_root_of_every_row_is_read_back() {
    let runs = runs_dir();
    let dir = folder("back");
    let file = dir.join("l.eig");
    let path = file.to_str().unwrap();
    let mut roots = 0;
    for (sample, title, sweep, more) in [
        (
            "plane.avl",
            "Plane Vanilla",
            ["--speed", "10:30:5"],
            &[][..],
        ),
        (
            "bd.avl",
            "Bubble Dancer RES",
            ["--speed", "8:20:7"],
            &["--level"],
        ),
        (
            "supra.avl",
            "Supra",
            ["--mass", "0.5:3:25"],
            &["--approximate"],
        ),
        (
            "b737.avl",
            "Boeing 737-800",
            ["--speed", "150:300:4"],
            &["--rate-terms"],
        ),
    ] {
        let args = [&["locus", sample, "-q"], &sweep[..], more].concat();
        let plain = volar(&runs, &args);
        assert_eq!(plain.status.code(), Some(0), "{sample}");
        let out = volar(&runs, &[&args[..], &["--eig", path, "--force"]].concat());
        assert_eq!((out.status.code(), &out.stdout), (Some(0), &plain.stdout));
        assert_eq!(text(&out.stderr), "", "{sample}");
        let json = volar(&runs, &[&args[..], &["--json"]].concat());
        let v: Value = serde_json::from_slice(&json.stdout).unwrap();
        let want = rows(&v);

        let eig = std::fs::read_to_string(&file).unwrap();
        let head: Vec<&str> = eig.lines().take(3).collect();
        assert!(head[0].starts_with(&format!("# {title}")), "{}", head[0]);
        let name = v["parameter"].as_str().unwrap();
        let values: Vec<String> = v["series"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap().to_string())
            .collect();
        let says = format!("# {name} of the run cases: {}", values.join(" "));
        assert_eq!(head[1], says, "{sample}");
        assert_eq!(head[2], "#   Run case     Eigenvalue");

        let data = read_eig_file(&eig).unwrap();
        assert!(!data.read_error);
        for (k, got) in data.runs.iter().enumerate() {
            let want = want.get(k).map_or(&[][..], |w| w);
            assert_eq!(got.len(), want.len(), "{sample} row {k}");
            for (g, w) in got.iter().zip(want) {
                for (g, w) in [(g.re, w.re), (g.im, w.im)] {
                    assert!((g - w).abs() <= 5.1e-8 * w.abs(), "{sample}: {g} {w}");
                }
                roots += 1;
            }
        }
    }
    assert!(roots > 250, "{roots}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The plus signs of `plane-overlay.txt`: each one's middle.
fn signs() -> Vec<(f64, f64)> {
    let path = workspace_root().join("tests/data/locus-eig/plane-overlay.txt");
    let all = std::fs::read_to_string(path).unwrap();
    let strokes: Vec<[f64; 4]> = all
        .lines()
        .filter(|l| l.contains(" M "))
        .map(|l| {
            let n: Vec<f64> = l
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            n.try_into().unwrap()
        })
        .collect();
    let sign = |s: &[[f64; 4]]| {
        let [up, across] = s else { panic!("{s:?}") };
        assert!(up[0] == up[2] && across[1] == across[3], "{s:?}");
        (up[0], across[1])
    };
    strokes.chunks(2).map(sign).collect()
}

#[test]
fn avl_draws_the_roots() {
    let dir = folder("avl");
    for f in ["plane.avl", "plane.mass", "plane.run"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    let args = ["locus", "plane.avl", "--speed", "10:30:27"];
    let out = volar(&dir, &[&args[..], &["--eig", "locus.eig"]].concat());
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        text(&out.stderr),
        "volar locus: locus.eig: 27 rows, and AVL reads the first 25 run cases of an eigenvalue \
         file\n"
    );
    let page = doc_text("tests/data/locus-eig/README.md");
    assert!(page.contains("`volar locus plane.avl --speed 10:30:27 --eig locus.eig`"));
    let eig = std::fs::read_to_string(dir.join("locus.eig")).unwrap();
    assert_eq!(eig.lines().count(), 3 + 27 * 8);
    let data = read_eig_file(&eig).unwrap();
    // PLEMAP draws those with an imaginary part of at least -1e-4.
    let drawn = data.runs.iter().flatten().filter(|e| e.im >= -1.0e-4);
    let roots: Vec<Eigenvalue> = drawn.copied().collect();
    let signs = signs();
    assert_eq!((roots.len(), signs.len()), (25 * 5, 25 * 5));
    // One scale and one origin per axis put every sign on its root, to the
    // plot's whole units.
    let axis = |of: fn(&Eigenvalue) -> f64, at: fn(&(f64, f64)) -> f64| {
        let by = |a: &usize, b: &usize| of(&roots[*a]).total_cmp(&of(&roots[*b]));
        let low = (0..roots.len()).min_by(by).unwrap();
        let high = (0..roots.len()).max_by(by).unwrap();
        let scale = (at(&signs[high]) - at(&signs[low])) / (of(&roots[high]) - of(&roots[low]));
        assert!(scale > 300.0, "{scale}");
        for (r, s) in roots.iter().zip(&signs) {
            let want = at(&signs[low]) + (of(r) - of(&roots[low])) * scale;
            assert!((at(s) - want).abs() < 2.0, "{r:?} {s:?} {want}");
        }
    };
    axis(|e| e.re, |s| s.0);
    axis(|e| e.im, |s| s.1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_existing_file_is_kept() {
    let runs = runs_dir();
    let dir = folder("force");
    let file = dir.join("l.eig");
    let path = file.to_str().unwrap();
    std::fs::write(&file, "mine").unwrap();
    let args = [
        "locus",
        "plane.avl",
        "-q",
        "--speed",
        "10:30:27",
        "--eig",
        path,
    ];
    let out = volar(&runs, &args);
    assert_eq!((out.status.code(), out.stdout.len()), (Some(1), 0));
    assert_eq!(
        text(&out.stderr),
        format!("volar locus: {path} exists; add --force to replace it\n")
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
    let out = volar(&runs, &[&args[..], &["--force"]].concat());
    // Quiet: without the note on the 25 run cases.
    assert_eq!(
        (out.status.code(), text(&out.stderr)),
        (Some(0), String::new())
    );
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .starts_with("# Plane")
    );
    // --force needs a file to write; one in no folder can't be.
    let out = volar(
        &runs,
        &["locus", "plane.avl", "--speed", "10:30:3", "--force"],
    );
    assert_eq!(out.status.code(), Some(2));
    let gone = dir.join("gone").join("l.eig");
    let gone = gone.to_str().unwrap();
    let out = volar(
        &runs,
        &["locus", "plane.avl", "--speed", "10:30:3", "--eig", gone],
    );
    assert_eq!((out.status.code(), out.stdout.len()), (Some(1), 0));
    let said = text(&out.stderr);
    assert!(
        said.starts_with(&format!("volar locus: can't write {gone}: ")),
        "{said}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
