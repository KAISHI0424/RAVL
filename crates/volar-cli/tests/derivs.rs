//! T379: `volar derivs FILE.avl [--case N] [--body]` prints AVL's total
//! forces and stability-axis derivatives (the ST listing), or the
//! geometry-axis derivatives (SB) with `--body`.
//!
//! - testdes (AVL's default case): equal to AVL's `text/st-1.txt`,
//!   `text/sb-1.txt` and (`--mixed`, T703) `text/sm-1.txt` byte for byte.
//! - The other solver samples, whose first run cases need trim, solved at
//!   AVL's state (alpha, beta and every deflection from AVL's
//!   full-precision `st-1.txt` MRF file, set with the T381 overrides):
//!   every line of ST, SB and SM equals AVL's text but for the sign of a
//!   printed zero. `--mixed` with `--body` exits 2.
//! - vanilla's case 1 trimmed by VOLAR itself (T759): AVL's ST listing but
//!   for zero signs. A case that doesn't exist: the exact message, exit 1.

use std::path::Path;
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

fn avl_text(name: &str, kind: &str) -> String {
    std::fs::read_to_string(outputs_dir().join(format!("{name}/text/{kind}-1.txt")))
        .unwrap()
        .replace("\r\n", "\n")
}

/// `line` with each printed negative zero written as a positive one (a
/// whole field only).
fn unsigned_zeros(line: &str) -> String {
    let mut out = line.to_string();
    for z in ["-0.0000000", "-0.000000", "-0.00000", "-0.0000", "-0.000"] {
        let mut parts = out.split(z);
        let mut s = parts.next().unwrap().to_string();
        for part in parts {
            if part.starts_with(|c: char| c.is_ascii_digit()) {
                s += z;
            } else {
                s += " ";
                s += &z[1..];
            }
            s += part;
        }
        out = s;
    }
    out
}

#[test]
fn testdes_equals_avls_st_and_sb() {
    let dir = runs_dir();
    for (args, kind) in [
        (&["derivs", "testdes.avl"][..], "st"),
        (&["derivs", "testdes.avl", "--body"][..], "sb"),
        (&["derivs", "testdes.avl", "--mixed"][..], "sm"),
    ] {
        let out = volar(&dir, args);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        assert_eq!(text(&out.stdout), avl_text("testdes", kind), "{kind}");
        assert_eq!(text(&out.stderr), "");
    }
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
fn trimmed_samples_at_avls_state() {
    let dir = runs_dir();
    let mut lines = 0;
    let mut exact = 0;
    for name in ["vanilla", "plane", "bd", "b737", "supra"] {
        let file = format!("{name}.avl");
        let state = avl_state(name);
        for kind in ["st", "sb", "sm"] {
            let mut args = vec!["derivs", file.as_str()];
            args.extend(state.iter().map(String::as_str));
            match kind {
                "sb" => args.push("--body"),
                "sm" => args.push("--mixed"),
                _ => {}
            }
            let out = volar(&dir, &args);
            assert_eq!(out.status.code(), Some(0), "{name}: {}", text(&out.stderr));
            let got = text(&out.stdout);
            let want = avl_text(name, kind);
            let (g, w): (Vec<&str>, Vec<&str>) = (got.lines().collect(), want.lines().collect());
            assert_eq!(g.len(), w.len(), "{name} {kind}");
            for (i, (a, b)) in g.iter().zip(&w).enumerate() {
                if a == b {
                    exact += 1;
                }
                assert_eq!(
                    unsigned_zeros(a),
                    unsigned_zeros(b),
                    "{name} {kind} line {}",
                    i + 1
                );
            }
            lines += w.len();
        }
    }
    eprintln!("{exact} of {lines} lines byte for byte");
    assert_eq!(lines, 1079);
}

#[test]
fn trimmed_and_refused_cases() {
    let dir = runs_dir();
    // T759: vanilla's case 1, trimmed by VOLAR itself, gives AVL's ST
    // listing but for the sign of printed zeros.
    let out = volar(&dir, &["derivs", "vanilla.avl"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let got = text(&out.stdout);
    let want = avl_text("vanilla", "st");
    assert_eq!(got.lines().count(), want.lines().count());
    for (a, b) in got.lines().zip(want.lines()) {
        assert_eq!(unsigned_zeros(a), unsigned_zeros(b));
    }
    let out = volar(&dir, &["derivs", "circle.avl", "--case", "2", "--body"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar derivs: circle.run: run case 2 does not exist (1 read)\n"
    );
    let out = volar(&dir, &["derivs", "testdes.avl", "--case", "0"]);
    assert_eq!(out.status.code(), Some(2));
    // T703: one derivative listing at a time.
    let out = volar(&dir, &["derivs", "testdes.avl", "--mixed", "--body"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(
        text(&out.stderr)
            .starts_with("error: the argument '--mixed' cannot be used with '--body'\n"),
        "{}",
        text(&out.stderr)
    );
    // --case all prints one ST listing per direct case.
    let all = volar(&dir, &["derivs", "circle.avl", "--case", "all"]);
    let one = volar(&dir, &["derivs", "circle.avl"]);
    assert_eq!(all.status.code(), Some(0));
    assert_eq!(all.stdout, one.stdout);
    assert!(text(&one.stdout).contains("Stability-axis derivatives..."));
}
