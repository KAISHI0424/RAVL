//! T717: `volar solve --mrf DIR` also writes AVL's machine-readable files
//! of each solved case (`ft-N.txt`, `st-N.txt`, `sb-N.txt`, `sm-N.txt`,
//! `fn-N.txt`, `fs-N.txt` for run case N) into a folder.
//!
//! - testdes (AVL's default case), and vanilla, plane, bd, b737 and supra
//!   at AVL's state (alpha, beta and every deflection from AVL's
//!   full-precision `st-1.txt`, set with the T381 overrides): every file
//!   agrees with AVL's reference file through `volar diff-mrf --tol 1e-10`
//!   (T718: same text and layout, each number within 1e-10 of its line's
//!   largest). In `fs-1.txt`, strips whose lift is rounding noise in
//!   AVL's own solution (`|cl| < 1e-12`) get AVL's C.P. field put in
//!   first, as volar-aero's outstrp_text does: there it is noise over
//!   noise.
//! - The listing on stdout is unchanged by `--mrf`.
//! - A folder that can't be made: the exact message, exit code 1.
//! - T740: `--case all` writes every case's files into the folder, each
//!   equal to what `--case N` writes alone (vanilla's five cases).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{outputs_dir, reference_case, runs_dir};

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

/// A fresh, empty scratch folder for this test.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-solve-mrf-{}-{tag}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

const KINDS: [&str; 6] = ["ft", "st", "sb", "sm", "fn", "fs"];

/// AVL's reference file of `kind` for run case 1 of `name`.
fn reference(name: &str, kind: &str) -> PathBuf {
    let top = outputs_dir().join(format!("{name}/{kind}-1.txt"));
    if top.is_file() {
        top
    } else {
        outputs_dir().join(format!("{name}/mrf/{kind}-1.txt"))
    }
}

/// `ours` with AVL's C.P. field put in on the strips whose lift is noise
/// in AVL's `fs-1.txt`; how many lines were patched.
fn patch_noise_cp(ours: &str, avl: &str) -> (String, usize) {
    let mut out = String::new();
    let mut patched = 0;
    for (g, w) in ours.lines().zip(avl.lines()) {
        let noise = w.len() == 4 + 14 * 23
            && w[4 + 8 * 23..4 + 9 * 23]
                .trim()
                .parse::<f64>()
                .is_ok_and(|cl| cl.abs() < 1e-12);
        if noise && g != w && g.len() == w.len() {
            out += &g[..w.len() - 23];
            out += &w[w.len() - 23..];
            patched += 1;
        } else {
            out += g;
        }
        out.push('\n');
    }
    (out, patched)
}

/// The overrides that put run case 1 of `name` at the state of AVL's ST
/// listing.
fn avl_state(name: &str) -> Vec<String> {
    let st = &reference_case(name).unwrap().stability[0];
    let mut args = vec![
        format!("--alpha={:e}", st.scalar("Alpha").unwrap()),
        format!("--beta={:e}", st.scalar("Beta").unwrap()),
    ];
    for (c, v) in &st.controls {
        args.push(format!("--control={c}={v:e}"));
    }
    args
}

#[test]
fn every_file_agrees_with_avls() {
    let dir = runs_dir();
    let mut files = 0;
    let mut patched = 0;
    for name in ["testdes", "vanilla", "plane", "bd", "b737", "supra"] {
        let out_dir = scratch(name);
        let file = format!("{name}.avl");
        let state = if name == "testdes" {
            vec![]
        } else {
            avl_state(name)
        };
        let mrf = format!("--mrf={}", out_dir.display());
        let mut args = vec!["solve", file.as_str()];
        args.extend(state.iter().map(String::as_str));
        let plain = volar(&dir, &args);
        args.push(&mrf);
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
        assert_eq!(out.stdout, plain.stdout, "{name}: stdout unchanged");
        let mut written: Vec<String> = std::fs::read_dir(&out_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        written.sort();
        let mut want: Vec<String> = KINDS.iter().map(|k| format!("{k}-1.txt")).collect();
        want.sort();
        assert_eq!(written, want, "{name}");
        for kind in KINDS {
            let ours = out_dir.join(format!("{kind}-1.txt"));
            let avl = reference(name, kind);
            if kind == "fs" {
                let (text_, n) = patch_noise_cp(
                    &std::fs::read_to_string(&ours).unwrap(),
                    &std::fs::read_to_string(&avl).unwrap().replace("\r\n", "\n"),
                );
                std::fs::write(&ours, text_).unwrap();
                patched += n;
            }
            let d = volar(
                &dir,
                &[
                    "diff-mrf",
                    ours.to_str().unwrap(),
                    avl.to_str().unwrap(),
                    "--tol=1e-10",
                ],
            );
            assert_eq!(
                d.status.code(),
                Some(0),
                "{name} {kind}: {}{}",
                text(&d.stdout),
                text(&d.stderr)
            );
            files += 1;
        }
        std::fs::remove_dir_all(&out_dir).unwrap();
    }
    assert_eq!(files, 36);
    eprintln!("{patched} noise C.P. fields put in");
    if volar_testdata::GLIBC_MATH {
        assert_eq!(patched, NOISY_CP);
    }
}

/// Strip lines of the five trimmed samples' `fs-1.txt` whose noise C.P.
/// differs from AVL's (with glibc; volar-aero's outstrp_text finds the same 57).
const NOISY_CP: usize = 57;

#[test]
fn case_numbers_name_the_files() {
    let dir = runs_dir();
    let out_dir = scratch("circle");
    let mrf = format!("--mrf={}", out_dir.join("a/b").display());
    let out = volar(&dir, &["solve", "circle.avl", "--case", "all", &mrf]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    for kind in KINDS {
        assert!(
            out_dir.join(format!("a/b/{kind}-1.txt")).is_file(),
            "{kind}"
        );
    }
    let ft = std::fs::read_to_string(out_dir.join("a/b/ft-1.txt")).unwrap();
    assert!(ft.starts_with("TOT\nVERSION 1.0\n"));
    std::fs::remove_dir_all(&out_dir).unwrap();
}

#[test]
fn a_folder_that_cant_be_made() {
    let dir = runs_dir();
    let out_dir = scratch("blocked");
    std::fs::write(&out_dir, "a file, not a folder").unwrap();
    let target = out_dir.join("sub");
    let mrf = format!("--mrf={}", target.display());
    let out = volar(&dir, &["solve", "testdes.avl", &mrf]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let err = text(&out.stderr);
    assert!(
        err.starts_with(&format!(
            "volar solve: can't make the folder {}: ",
            target.display()
        )),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    std::fs::remove_file(&out_dir).unwrap();
    // --mrf and --json don't go together.
    let out = volar(&dir, &["solve", "testdes.avl", "--json", "--mrf=x"]);
    assert_eq!(out.status.code(), Some(2));
}

/// T740: `--case all --mrf DIR` writes each run case's six files into the
/// one folder, named by the case number (T717's `<kind>-<case>.txt`), and
/// each equals the file `--case N --mrf` writes for that case alone, byte
/// for byte. The listing on stdout is `--case all`'s.
#[test]
fn every_case_of_vanilla() {
    let dir = runs_dir();
    let all = scratch("vanilla-all");
    let mrf = format!("--mrf={}", all.display());
    let out = volar(&dir, &["solve", "vanilla.avl", "--case", "all", &mrf]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let plain = volar(&dir, &["solve", "vanilla.avl", "--case", "all"]);
    assert_eq!(out.stdout, plain.stdout);
    let mut written: Vec<String> = std::fs::read_dir(&all)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    written.sort();
    let mut want: Vec<String> = (1..=5)
        .flat_map(|k| KINDS.map(|kind| format!("{kind}-{k}.txt")))
        .collect();
    want.sort();
    assert_eq!(written, want);
    for k in 1..=5 {
        let one = scratch(&format!("vanilla-{k}"));
        let mrf = format!("--mrf={}", one.display());
        let case = k.to_string();
        let out = volar(&dir, &["solve", "vanilla.avl", "--case", &case, &mrf]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        for kind in KINDS {
            let name = format!("{kind}-{k}.txt");
            let a = std::fs::read(all.join(&name)).unwrap();
            let b = std::fs::read(one.join(&name)).unwrap();
            assert!(!b.is_empty(), "{name}");
            assert_eq!(text(&a), text(&b), "{name}");
        }
        assert_eq!(std::fs::read_dir(&one).unwrap().count(), 6, "case {k}");
        std::fs::remove_dir_all(&one).unwrap();
    }
    std::fs::remove_dir_all(&all).unwrap();
}
