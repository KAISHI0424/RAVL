//! T3123: the eigenvalues of models whose neutral states form a chain. A
//! body alone (`tests/data/smallest-models/pod.avl`) has no roll damping,
//! so roll rate, bank, side velocity and side position follow one another
//! and their four zero eigenvalues come out of a general eigensolver as
//! about 1e-4 1/s. AVL's balancing finds them exactly zero and leaves them
//! out; so does VOLAR.
//!
//! The recorded MODE sessions (`smallest-models/modes`, see the README) of
//! that body and of the plate with one vortex element: `volar modes` prints
//! AVL's eigenvalue file, and `volar replay` its terminal text, that file
//! and the run-case file.

use std::path::Path;

use assert_cmd::Command;
use volar_testdata::{GLIBC_MATH, workspace_root};

fn models() -> std::path::PathBuf {
    workspace_root().join("tests/data/smallest-models")
}

fn volar(args: &[&str]) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn read(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

/// The same eigenvalue file: byte for byte with glibc, else each number to
/// one unit of its eighth digit.
fn same_eig(got: &str, want: &str) {
    if GLIBC_MATH {
        assert_eq!(got, want);
        return;
    }
    let rows = |t: &str| -> Vec<Vec<f64>> {
        let row = |l: &str| l.split_whitespace().map(|w| w.parse().unwrap()).collect();
        t.lines().skip(3).map(row).collect()
    };
    let (g, w) = (rows(got), rows(want));
    assert_eq!(g.len(), w.len());
    for (g, w) in g.iter().zip(&w) {
        assert_eq!((g.len(), g[0]), (3, w[0]));
        assert!((g[1] - w[1]).abs() <= 1.01e-7 * w[1].abs(), "{g:?} {w:?}");
        assert_eq!(g[2], w[2]);
    }
}

#[test]
fn eigenvalues_are_those_avl_lists() {
    for (name, count) in [("pod", 5), ("plate", 4)] {
        let file = |f: String| models().join(f).display().to_string();
        let avl = file(format!("{name}.avl"));
        let (run, mass) = (
            file(format!("modes/{name}.run")),
            file(format!("modes/{name}.mass")),
        );
        let args = ["modes", &avl, "--run", &run, "--mass", &mass];
        let eig = volar(&[&args[..], &["--order", "eispack"]].concat());
        let want = read(&models().join(format!("modes/{name}.eig")));
        assert_eq!(want.lines().count(), 3 + count);
        same_eig(&eig, &want);
        // The JSON's modes are the same ones, each with its vector.
        let json: serde_json::Value =
            serde_json::from_str(&volar(&[&args[..], &["--json"]].concat())).unwrap();
        let case = &json["cases"][0];
        assert_eq!(case["modes"].as_array().unwrap().len(), count, "{name}");
        assert_eq!(case["eigenvalues"].as_array().unwrap().len(), count);
    }
}

#[test]
fn sessions_replay_as_recorded() {
    for name in ["pod", "plate"] {
        let dir = std::env::temp_dir().join(format!(
            "volar-neutral-{name}-{}",
            volar_testdata::test_id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let modes = models().join("modes");
        let copy = |from: std::path::PathBuf| {
            std::fs::copy(&from, dir.join(from.file_name().unwrap())).unwrap();
        };
        copy(models().join(format!("{name}.avl")));
        copy(models().join("pod.dat"));
        copy(modes.join(format!("{name}.mass")));
        let at = |p: std::path::PathBuf| p.display().to_string();
        volar(&[
            "replay",
            &at(dir.join(format!("{name}.avl"))),
            &at(modes.join(format!("{name}.keys"))),
            "--check",
            &at(modes.join(format!("{name}.log"))),
            "--round-off",
            "--skip-mode-shapes",
            "--dir",
            &at(dir.clone()),
        ]);
        let eig = format!("{name}.eig");
        same_eig(&read(&dir.join(&eig)), &read(&modes.join(&eig)));
        if GLIBC_MATH {
            let run = format!("{name}.run");
            assert_eq!(read(&dir.join(&run)), read(&modes.join(&run)));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
