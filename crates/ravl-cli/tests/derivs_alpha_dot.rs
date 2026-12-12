//! T1106: `ravl derivs --alpha-dot` prints RAVL's alpha-dot block (with
//! its beta-dot column, T1110) after the ST listing of each solved case.
//!
//! - plane's case 1 (trimmed from a fresh session, as OPER's first `X`):
//!   the output is the plain `ravl derivs` output followed by the block,
//!   and the block equals the one OPER's `ST` prints with the `O` menu's
//!   `AD` switch on (`ravl replay`, T1063) byte for byte.
//! - vanilla `--case all`: one block per solved case, each right after its
//!   case's ST listing.
//! - `--alpha-dot` with `--json`, `--body` or `--mixed` is refused (exit
//!   code 2, nothing on stdout).

use std::path::Path;
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::runs_dir;

const HEAD: &str = "\n RAVL: alpha-dot and beta-dot derivatives (lagged wake, not in AVL)...\n";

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

/// `ravl` with `args`: exit code 0, nothing on stderr, stdout.
fn stdout(dir: &Path, args: &[&str]) -> String {
    let out = ravl(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    assert_eq!(text(&out.stderr), "", "{args:?}");
    text(&out.stdout)
}

#[test]
fn plane_block_equals_opers() {
    let dir = runs_dir();
    let plain = stdout(&dir, &["derivs", "plane.avl"]);
    let with = stdout(&dir, &["derivs", "plane.avl", "--alpha-dot"]);
    let block = with.strip_prefix(&plain).expect("the plain output first");
    assert!(block.starts_with(HEAD), "{block}");
    assert_eq!(block.lines().count(), 11, "{block}");
    // OPER: O, AD on, X, ST to the screen, leave; then quit.
    let keys = std::env::temp_dir().join(format!("ravl-derivs-ad-{}.keys", std::process::id()));
    std::fs::write(&keys, "oper\no\nad\n\nx\nst\n\n\nquit\n").unwrap();
    let replay = stdout(&dir, &["replay", "plane.avl", keys.to_str().unwrap()]);
    let start = replay.find(HEAD).expect("OPER's block");
    let end = start + replay[start..].find("\n\n Operation").expect("the menu") + 1;
    assert_eq!(&replay[start..end], block);
    std::fs::remove_file(keys).unwrap();
}

#[test]
fn every_case_gets_its_block() {
    let dir = runs_dir();
    let with = stdout(
        &dir,
        &["derivs", "vanilla.avl", "--case", "all", "--alpha-dot"],
    );
    let listings = with.matches(" Stability-axis derivatives...").count();
    assert!(listings > 1, "{with}");
    assert_eq!(with.matches(HEAD).count(), listings);
    // Each block follows its case's spiral line and precedes the next
    // case's head.
    for (k, _) in with.match_indices(HEAD) {
        let before = &with[..k];
        let last_st = before.rfind(" Stability-axis derivatives...").unwrap();
        assert!(!before[last_st..].contains("RAVL"), "one block per ST");
    }
}

#[test]
fn refused_with_other_listings() {
    let dir = runs_dir();
    for other in ["--json", "--body", "--mixed"] {
        let out = ravl(&dir, &["derivs", "plane.avl", "--alpha-dot", other]);
        assert_eq!(out.status.code(), Some(2), "{other}");
        assert_eq!(text(&out.stdout), "", "{other}");
        assert!(
            text(&out.stderr).starts_with("error: the argument '--alpha-dot' cannot be used with"),
            "{other}: {}",
            text(&out.stderr)
        );
    }
}
