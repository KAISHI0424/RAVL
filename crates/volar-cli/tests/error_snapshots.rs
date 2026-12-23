//! T611: `volar check`'s whole error output for five broken inputs, as
//! `insta` snapshots (`crates/volar-cli/tests/snapshots/`): the one-line
//! error, then the source lines with the marker (T610). Each input is a
//! scenario file the reference AVL 3.52 also refuses (`load-summary.txt`
//! has no summary for it), run in its own folder as a user runs it.
//! `cargo insta review` (or `INSTA_UPDATE=always`) updates them.

use assert_cmd::Command;
use volar_testdata::workspace_root;

/// `volar check <file>` in `tests/data/avl-quirks/<folder>`: exit code and
/// standard error; standard output must be empty.
fn refused(folder: &str, file: &str) -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .current_dir(workspace_root().join("tests/data/avl-quirks").join(folder))
        .args(["check", file])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{file}");
    assert!(out.stdout.is_empty(), "{file}");
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn bad_number() {
    insta::assert_snapshot!(refused("read-errors", "r01_mach.avl"));
}

#[test]
fn file_ends_early() {
    insta::assert_snapshot!(refused("eof", "s_angle.avl"));
}

#[test]
fn spanwise_stop() {
    insta::assert_snapshot!(refused("nspan-surface", "u_ns1_sec3.avl"));
}

#[test]
fn non_ascii_line() {
    insta::assert_snapshot!(refused("utf8-lines", "w04_split_in_number.avl"));
}

#[test]
fn shape_file_stop() {
    insta::assert_snapshot!(refused("shape-warn", "s10_first_dup.avl"));
}

/// The five inputs are files AVL refuses too.
#[test]
fn avl_refuses_the_same_files() {
    let summary = std::fs::read_to_string(workspace_root().join("tests/data/load-summary.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    for name in [
        "read-errors/r01_mach.avl",
        "eof/s_angle.avl",
        "nspan-surface/u_ns1_sec3.avl",
        "utf8-lines/w04_split_in_number.avl",
        "shape-warn/s10_first_dup.avl",
    ] {
        let at = summary
            .find(&format!("\n== {name}\n"))
            .unwrap_or_else(|| panic!("{name} not in load-summary.txt"));
        let next = &summary[at + name.len() + 5..];
        assert!(
            next.is_empty() || next.starts_with("== "),
            "{name}: AVL loaded it"
        );
    }
}
