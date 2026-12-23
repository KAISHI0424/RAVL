//! T907: `--case` takes lists and ranges (`--case 1,3`, `--case 2-4`) in
//! solve, derivs, hinge, shear and trim (and modes).
//!
//! - vanilla `--case 2-4` equals cases 2, 3 and 4 run one by one, for each
//!   command; `--case 4,1` runs case 4, then case 1; `--json` lists the
//!   cases in the order given.
//! - `--case 4-2`, `--case 0-1` and `--case 1,,2` give clap's exact errors
//!   and exit code 2.
//! - A case past the run file's in a list: the exact message, exit code 1.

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

/// Each command with the options that select its listing.
const COMMANDS: [&[&str]; 5] = [
    &["solve"],
    &["derivs", "--body"],
    &["hinge"],
    &["shear"],
    &["trim"],
];

/// `cmd` on vanilla with `--case case`: (exit code, stdout, stderr).
fn vanilla(cmd: &[&str], case: &str) -> (Option<i32>, String, String) {
    let mut args = cmd.to_vec();
    args.extend(["vanilla.avl", "--case", case]);
    let out = volar(&runs_dir(), &args);
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn ranges_and_lists_equal_single_cases() {
    for cmd in COMMANDS {
        let one: Vec<String> = (1..=5)
            .map(|k| {
                let (code, stdout, stderr) = vanilla(cmd, &k.to_string());
                assert_eq!((code, stderr.as_str()), (Some(0), ""), "{cmd:?} {k}");
                assert!(!stdout.is_empty());
                stdout
            })
            .collect();
        let (code, range, stderr) = vanilla(cmd, "2-4");
        assert_eq!((code, stderr.as_str()), (Some(0), ""), "{cmd:?}");
        assert_eq!(range, one[1..4].concat(), "{cmd:?} 2-4");
        let (code, list, _) = vanilla(cmd, "4,1");
        assert_eq!(code, Some(0), "{cmd:?}");
        assert_eq!(list, one[3].clone() + &one[0], "{cmd:?} 4,1");
        let (code, mixed, _) = vanilla(cmd, "5,1-2");
        assert_eq!(code, Some(0), "{cmd:?}");
        assert_eq!(mixed, one[4].clone() + &one[0] + &one[1], "{cmd:?} 5,1-2");
    }
}

#[test]
fn json_lists_the_cases_in_order() {
    let (code, stdout, _) = vanilla(&["solve", "--json"], "3,1-2");
    assert_eq!(code, Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let cases: Vec<u64> = v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["case"].as_u64().unwrap())
        .collect();
    assert_eq!(cases, [3, 1, 2]);
    assert_eq!(v["skipped"].as_array().unwrap().len(), 0);
}

#[test]
fn clap_errors() {
    let wanted = [
        ("4-2", "the range 4-2 goes down (write 2-4)"),
        (
            "0-1",
            "\"0\" is not a run case number: must be a whole number from 1 up",
        ),
        ("1,,2", "the list \"1,,2\" has an empty item"),
        (
            "2-",
            "\"\" is not a run case number: must be a whole number from 1 up",
        ),
        (
            "x",
            "must be a whole number from 1 up, all, or a list such as 1,3 or 2-4",
        ),
    ];
    for cmd in COMMANDS {
        for (case, why) in wanted {
            let (code, stdout, stderr) = vanilla(cmd, case);
            assert_eq!(code, Some(2), "{cmd:?} {case}");
            assert_eq!(stdout, "", "{cmd:?} {case}");
            assert_eq!(
                stderr,
                format!(
                    "error: invalid value '{case}' for '--case <N|all>': {why}\n\n\
                     For more information, try '--help'.\n"
                ),
                "{cmd:?} {case}"
            );
        }
    }
}

#[test]
fn a_case_past_the_file() {
    let (code, stdout, stderr) = vanilla(&["solve"], "9,2");
    assert_eq!(code, Some(1));
    assert_eq!(stdout, "");
    assert_eq!(
        stderr,
        "volar solve: vanilla.run: run case 9 does not exist (5 read)\n"
    );
    let out = volar(&runs_dir(), &["modes", "supra.avl", "--case", "1,9"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar modes: supra.run has 5 run cases, not 9\n"
    );
}
