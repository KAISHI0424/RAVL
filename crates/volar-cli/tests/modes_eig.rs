//! T913: `volar modes --eig FILE` also writes AVL's eigenvalue file (what
//! the MODE menu's `W` command writes).
//!
//! - The nine SYS_CASES samples, with `--json` on stdout: the file equals
//!   the text output of `volar modes` byte for byte, and AVL's `eig.txt`:
//!   the header byte for byte, per run case the same lines once both are
//!   sorted (with glibc; off glibc the last digit may differ, numbers
//!   within 1e-6 of each eigenvalue's size).
//! - Without `--json`, stdout is the same text as the file.
//! - An unwritable path: the exact message, exit code 1.
//! - T1524: an existing eigenvalue file is refused before any work (exit
//!   1, `volar modes: FILE exists; add --force to replace it`, the file
//!   unchanged), as AVL's `W` asks before it overwrites; `--force`
//!   replaces it; `--force` with neither `--eig` nor `--output` is a usage
//!   error.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{SYS_CASES, outputs_dir, runs_dir};

fn volar(dir: &Path, args: &[&str]) -> Output {
    Command::cargo_bin("volar")
        .unwrap()
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn scratch(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "volar-modes-eig-{}-{tag}.txt",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_file(&p);
    p
}

/// The header (3 lines) and, per run case, its sorted lines.
fn split(eig: &str) -> (Vec<String>, BTreeMap<u32, Vec<String>>) {
    let lines: Vec<&str> = eig.lines().collect();
    let head = lines[..3].iter().map(|l| l.to_string()).collect();
    let mut cases: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for l in &lines[3..] {
        let k: u32 = l[..8].trim().parse().unwrap();
        cases.entry(k).or_default().push(l.to_string());
    }
    for v in cases.values_mut() {
        v.sort();
    }
    (head, cases)
}

#[test]
fn files_agree_with_avls() {
    let dir = runs_dir();
    let (mut lines, mut equal) = (0, 0);
    for name in SYS_CASES {
        let file = format!("{name}.avl");
        let eig = scratch(name);
        let arg = format!("--eig={}", eig.display());
        let out = volar(&dir, &["modes", &file, "--json", &arg]);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        assert!(text(&out.stdout).starts_with("{\"cases\":"), "{name}");
        let got = std::fs::read_to_string(&eig).unwrap();
        let plain = volar(&dir, &["modes", &file]);
        assert_eq!(got, text(&plain.stdout), "{name}");
        let want = std::fs::read_to_string(outputs_dir().join(name).join("eig.txt"))
            .unwrap()
            .replace("\r\n", "\n");
        let ((gh, gc), (wh, wc)) = (split(&got), split(&want));
        assert_eq!(gh, wh, "{name}");
        assert_eq!(
            gc.keys().collect::<Vec<_>>(),
            wc.keys().collect::<Vec<_>>(),
            "{name}"
        );
        for (k, w) in &wc {
            assert_eq!(gc[k].len(), w.len(), "{name} case {k}");
            for (a, b) in gc[k].iter().zip(w) {
                lines += 1;
                if a == b {
                    equal += 1;
                    continue;
                }
                if volar_testdata::GLIBC_MATH {
                    panic!("{name} case {k}:\n{a}\n{b}");
                }
                assert_eq!(a.len(), b.len(), "{name} case {k}");
                let nums = |l: &str| -> Vec<f64> {
                    l.split_whitespace()
                        .skip(1)
                        .map(|t| t.parse().unwrap())
                        .collect()
                };
                let (x, y) = (nums(a), nums(b));
                let size = y[0].hypot(y[1]);
                assert!(
                    (x[0] - y[0]).hypot(x[1] - y[1]) <= 1e-6 * size,
                    "{name} case {k}:\n{a}\n{b}"
                );
            }
        }
        std::fs::remove_file(&eig).unwrap();
    }
    assert_eq!(lines, 312);
    if volar_testdata::GLIBC_MATH {
        assert_eq!(equal, 312);
    }
}

#[test]
fn text_mode_and_refusals() {
    let dir = runs_dir();
    let eig = scratch("text");
    let arg = format!("--eig={}", eig.display());
    let out = volar(&dir, &["modes", "supra.avl", "--case", "2", &arg]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(std::fs::read(&eig).unwrap(), out.stdout);
    std::fs::remove_file(&eig).unwrap();
    let missing = std::env::temp_dir()
        .join(format!(
            "volar-modes-eig-{}-no-such-folder",
            volar_testdata::test_id()
        ))
        .join("eig.txt");
    let arg = format!("--eig={}", missing.display());
    let out = volar(&dir, &["modes", "supra.avl", "--case", "1", &arg]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let err = text(&out.stderr);
    assert!(
        err.starts_with(&format!("volar modes: can't write {}: ", missing.display())),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn existing_eig_file_needs_force() {
    let dir = std::env::temp_dir().join(format!(
        "volar-modes-eig-force-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["plane.avl", "plane.run", "plane.mass"] {
        std::fs::copy(runs_dir().join(f), dir.join(f)).unwrap();
    }
    std::fs::write(dir.join("plane.eig"), "old").unwrap();
    let out = volar(&dir, &["modes", "plane.avl", "--eig", "plane.eig"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar modes: plane.eig exists; add --force to replace it\n"
    );
    assert_eq!(std::fs::read(dir.join("plane.eig")).unwrap(), b"old");
    let out = volar(
        &dir,
        &["modes", "plane.avl", "--eig", "plane.eig", "--force"],
    );
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(std::fs::read(dir.join("plane.eig")).unwrap(), out.stdout);
    let out = volar(&dir, &["modes", "plane.avl", "--force"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    let _ = std::fs::remove_dir_all(&dir);
}
