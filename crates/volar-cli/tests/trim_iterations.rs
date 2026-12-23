//! T910: `volar trim --max-iterations N` sets EXEC's iteration limit
//! (AVL's NITMAX, 20 by default).
//!
//! - plane case 1 takes 3 Newton steps: with `--max-iterations 2` it fails
//!   with AVL's convergence message and exit code 1; with 3 (and 20) the
//!   output equals the default's byte for byte, text and JSON.
//! - bd case 2 (4 steps): 3 fails, 4 converges; `--case all` skips the
//!   failed cases and names them.
//! - 0, negative and non-numbers are clap errors (exit code 2).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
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
    String::from_utf8_lossy(b).into_owned()
}

#[test]
fn limits_below_and_at_the_steps_needed() {
    let dir = runs_dir();
    for (file, case, steps, run) in [
        ("plane.avl", "1", 3, "plane.run"),
        ("bd.avl", "2", 4, "bd.run"),
    ] {
        for json in [false, true] {
            let mut base = vec!["trim", file, "--case", case];
            if json {
                base.push("--json");
            }
            let default = volar(&dir, &base);
            assert_eq!(default.status.code(), Some(0), "{file}");
            for limit in [steps, 20] {
                let n = format!("--max-iterations={limit}");
                let mut args = base.clone();
                args.push(&n);
                let out = volar(&dir, &args);
                assert_eq!(out.status.code(), Some(0), "{file} {limit}");
                assert_eq!(out.stdout, default.stdout, "{file} {limit} json {json}");
                assert_eq!(out.stderr, default.stderr, "{file} {limit}");
            }
            if json {
                continue;
            }
            let n = format!("--max-iterations={}", steps - 1);
            let mut args = base.clone();
            args.push(&n);
            let out = volar(&dir, &args);
            assert_eq!(out.status.code(), Some(1), "{file}");
            assert_eq!(text(&out.stdout), "", "{file}");
            assert_eq!(
                text(&out.stderr),
                format!("volar trim: run case {case} of {run}: Trim convergence failed\n"),
                "{file}"
            );
        }
    }
}

#[test]
fn every_case_with_a_low_limit() {
    let dir = runs_dir();
    // bd case 1 trims within 3 steps, case 2 needs 4.
    let out = volar(
        &dir,
        &["trim", "bd.avl", "--case", "2,1", "--max-iterations=3"],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar trim: skipped run case 2 of bd.run: Trim convergence failed\n\
         volar trim: 1 of 2 run cases failed to trim and was skipped\n"
    );
    let one = volar(&dir, &["trim", "bd.avl", "--case", "1"]);
    assert_eq!(one.status.code(), Some(0));
    assert_eq!(out.stdout, one.stdout);
}

#[test]
fn clap_errors() {
    let dir = runs_dir();
    for bad in ["0", "-1", "x", "2.5", ""] {
        let n = format!("--max-iterations={bad}");
        let out = volar(&dir, &["trim", "plane.avl", &n]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert_eq!(text(&out.stdout), "", "{bad}");
        assert_eq!(
            text(&out.stderr),
            format!(
                "error: invalid value '{bad}' for '--max-iterations <N>': must be a whole \
                 number from 1 up\n\nFor more information, try '--help'.\n"
            ),
            "{bad}"
        );
    }
    // Only `volar trim` has it.
    let out = volar(&dir, &["solve", "plane.avl", "--max-iterations=3"]);
    assert_eq!(out.status.code(), Some(2));
}
