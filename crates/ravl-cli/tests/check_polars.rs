//! T1102: `ravl check --polars FILE` checks a section-polar side file
//! against the `.avl` file, as `ravl solve --polars` reads it.
//!
//! - testcdcl-section with `tests/data/polars`: the plain report, then
//!   `section.polars: 2 of 2 sections have a polar (2 polar tables)`
//!   (exit code 0); a side file naming one section counts 1 of 2.
//! - Each `SideFileError` kind is one exact diagnostic line
//!   `FILE:LINE: error: ...` (exit code 1), after the plain report.
//! - An unreadable side file: `ravl check: can't read ...` on stderr
//!   (exit code 1).
//! - `--solve --polars` solves the run case with the polars; `--polars`
//!   with `--json` gives a `polars` object (T1161).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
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

/// A folder with testcdcl-section.avl, tests/data/polars' run file
/// (as testcdcl-section.run), side file and CSVs.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-check-polars-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(
        runs_dir().join("testcdcl-section.avl"),
        d.join("testcdcl-section.avl"),
    )
    .unwrap();
    let data = workspace_root().join("tests/data/polars");
    std::fs::copy(data.join("section.run"), d.join("testcdcl-section.run")).unwrap();
    for f in ["section.polars", "root.csv", "tip.csv"] {
        std::fs::copy(data.join(f), d.join(f)).unwrap();
    }
    d
}

/// `ravl check` with `args` in `dir`: exit code and stdout, nothing on
/// stderr.
fn check(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = ravl(dir, args);
    assert_eq!(text(&out.stderr), "", "{args:?}");
    (out.status.code(), text(&out.stdout))
}

#[test]
fn a_valid_side_file_is_counted() {
    let d = scratch("valid");
    let (code, plain) = check(&d, &["check", "testcdcl-section.avl"]);
    assert_eq!(code, Some(0));
    assert!(
        plain.ends_with("testcdcl-section.run: 1 run case, 0 warnings\n"),
        "{plain}"
    );
    let (code, with) = check(
        &d,
        &[
            "check",
            "testcdcl-section.avl",
            "--polars",
            "section.polars",
        ],
    );
    assert_eq!(code, Some(0));
    assert_eq!(
        with,
        plain.clone() + "section.polars: 2 of 2 sections have a polar (2 polar tables)\n" + SUMMARY
    );
    // T1438: with the `swept` line, one line says so after the count.
    let side = std::fs::read_to_string(d.join("section.polars")).unwrap();
    std::fs::write(d.join("swept.polars"), format!("swept\n{side}")).unwrap();
    let (code, swept) = check(
        &d,
        &["check", "testcdcl-section.avl", "--polars", "swept.polars"],
    );
    assert_eq!(code, Some(0));
    assert_eq!(
        swept,
        plain.clone()
            + "swept.polars: 2 of 2 sections have a polar (2 polar tables)\n"
            + "swept.polars: simple sweep theory on (swept)\n"
            + SUMMARY
    );
    std::fs::write(d.join("one.polars"), "# the root only\nWING, 1, root.csv\n").unwrap();
    let (code, one) = check(
        &d,
        &["check", "testcdcl-section.avl", "--polars", "one.polars"],
    );
    assert_eq!(code, Some(0));
    assert!(
        one.ends_with(
            "\none.polars: 1 of 2 sections have a polar (1 polar table)\n\
             WING  section 1: table 1, Re 5.000e5 to 2.000e6, Mach 0.00 to 0.00, cl -0.300 to 0.900\n\
             WING  section 2: none\n"
        ),
        "{one}"
    );
}

/// T1132: tests/data/polars' side file at a glance
/// (`polar_summary_text`).
const SUMMARY: &str = "\
WING  section 1: table 1, Re 5.000e5 to 2.000e6, Mach 0.00 to 0.00, cl -0.300 to 0.900
WING  section 2: table 2, Re 5.000e5 to 2.000e6, Mach 0.00 to 0.00, cl -0.280 to 0.850
";

/// T1132: a side file NAME.polars beside the .avl file is checked without
/// `--polars`, as the flag would check it; `--polars` names another.
#[test]
fn a_side_file_beside_the_avl_file() {
    let d = scratch("beside");
    let (_, plain) = check(&d, &["check", "testcdcl-section.avl"]);
    std::fs::copy(d.join("section.polars"), d.join("testcdcl-section.polars")).unwrap();
    let (code, beside) = check(&d, &["check", "testcdcl-section.avl"]);
    assert_eq!(code, Some(0));
    assert_eq!(
        beside,
        plain.clone()
            + "testcdcl-section.polars: 2 of 2 sections have a polar (2 polar tables)\n"
            + SUMMARY
    );
    std::fs::write(d.join("one.polars"), "WING, 2, tip.csv\n").unwrap();
    let (_, other) = check(
        &d,
        &["check", "testcdcl-section.avl", "--polars", "one.polars"],
    );
    assert!(
        other.ends_with("one.polars: 1 of 2 sections have a polar (1 polar table)\n\
             WING  section 1: none\n\
             WING  section 2: table 1, Re 5.000e5 to 2.000e6, Mach 0.00 to 0.00, cl -0.280 to 0.850\n"),
        "{other}"
    );
    assert!(!other.contains("testcdcl-section.polars"), "{other}");
}

#[test]
fn each_error_is_one_exact_diagnostic() {
    let d = scratch("errors");
    let (_, plain) = check(&d, &["check", "testcdcl-section.avl"]);
    let missing = std::fs::read_to_string(d.join("nofile.csv"))
        .unwrap_err()
        .to_string();
    std::fs::write(d.join("bad.csv"), "re,mach,alpha,cl,cd\n").unwrap();
    let bad_csv = ravl_io::polar::read_polar_csv("re,mach,alpha,cl,cd\n")
        .unwrap_err()
        .to_string();
    for (side, want) in [
        (
            "WING, 1\n",
            "1: error: expected `surface, section, polar file`".to_string(),
        ),
        (
            "# ok\nWING, 1, root.csv\nTAIL, 1, tip.csv\n",
            "3: error: no surface is named TAIL".to_string(),
        ),
        (
            "WING, 3, root.csv\n",
            "1: error: section 3 is not a number from 1 to 2".to_string(),
        ),
        (
            "WING, 1, root.csv\nWING, 1, tip.csv\n",
            "2: error: this section already has a polar (line 1)".to_string(),
        ),
        (
            "WING, 2, nofile.csv\n",
            format!("1: error: nofile.csv: {missing}"),
        ),
        (
            "WING, 2, bad.csv\n",
            format!("1: error: bad.csv: {bad_csv}"),
        ),
    ] {
        std::fs::write(d.join("side.polars"), side).unwrap();
        let (code, out) = check(
            &d,
            &["check", "testcdcl-section.avl", "--polars", "side.polars"],
        );
        assert_eq!(code, Some(1), "{side:?}");
        assert_eq!(out, format!("{plain}side.polars:{want}\n"), "{side:?}");
    }
}

#[test]
fn unreadable_side_file_and_refusals() {
    let d = scratch("unreadable");
    let (_, plain) = check(&d, &["check", "testcdcl-section.avl"]);
    let out = ravl(
        &d,
        &["check", "testcdcl-section.avl", "--polars", "none.polars"],
    );
    assert_eq!(out.status.code(), Some(1));
    let missing = std::fs::read_to_string(d.join("none.polars"))
        .unwrap_err()
        .to_string();
    assert_eq!(
        text(&out.stderr),
        format!("ravl check: can't read none.polars: {missing}\n")
    );
    assert_eq!(text(&out.stdout), plain);
}

/// T1161: with `--json`, the `polars` object holds the text line's counts
/// or its stop; the rest of the JSON is the plain one.
#[test]
fn json_holds_the_side_file() {
    let d = scratch("json");
    let json = |args: &[&str]| -> (Option<i32>, serde_json::Value) {
        let out = ravl(&d, args);
        assert_eq!(text(&out.stderr), "", "{args:?}");
        (
            out.status.code(),
            serde_json::from_slice(&out.stdout).unwrap(),
        )
    };
    let (code, plain) = json(&["check", "testcdcl-section.avl", "--json"]);
    assert_eq!(code, Some(0));
    assert!(plain.get("polars").is_none());
    let (code, mut v) = json(&[
        "check",
        "testcdcl-section.avl",
        "--json",
        "--polars",
        "section.polars",
    ]);
    assert_eq!(code, Some(0));
    let p = v.as_object_mut().unwrap().remove("polars").unwrap();
    assert_eq!(v, plain);
    assert_eq!(
        p,
        serde_json::json!({
            "file": "section.polars",
            "sections_with_polar": 2,
            "sections": 2,
            "tables": 2,
            // T1132: the summary, as serde writes the library's.
            "summary": [
                {"surface": "WING", "section": 1, "table": 0, "reynolds": [5e5, 2e6],
                 "mach": [0.0, 0.0], "cl": [-0.3, 0.9]},
                {"surface": "WING", "section": 2, "table": 1, "reynolds": [5e5, 2e6],
                 "mach": [0.0, 0.0], "cl": [-0.28, 0.85]},
            ],
            // T1176: every strip has a section polar.
            "uncovered_strips": [],
            // T1437: no `swept` line.
            "swept": false,
        })
    );
    // T1437: with the `swept` line, `swept` is true and nothing else
    // changes.
    let side = std::fs::read_to_string(d.join("section.polars")).unwrap();
    std::fs::write(d.join("swept.polars"), format!("swept\n{side}")).unwrap();
    let (code, mut s) = json(&[
        "check",
        "testcdcl-section.avl",
        "--json",
        "--polars",
        "swept.polars",
    ]);
    assert_eq!(code, Some(0));
    let mut q = s.as_object_mut().unwrap().remove("polars").unwrap();
    assert_eq!(s, plain);
    assert_eq!(q["swept"], serde_json::json!(true));
    q["swept"] = serde_json::json!(false);
    q["file"] = serde_json::json!("section.polars");
    assert_eq!(q, p);
    std::fs::write(
        d.join("bad.polars"),
        "WING, 1, root.csv\nTAIL, 1, tip.csv\n",
    )
    .unwrap();
    let (code, v) = json(&[
        "check",
        "testcdcl-section.avl",
        "--json",
        "--polars",
        "bad.polars",
    ]);
    assert_eq!(code, Some(1));
    assert_eq!(
        v["polars"],
        serde_json::json!({"file": "bad.polars", "error": {"line": 2, "message": "no surface is named TAIL"}})
    );
    let (code, v) = json(&[
        "check",
        "testcdcl-section.avl",
        "--json",
        "--polars",
        "none.polars",
    ]);
    assert_eq!(code, Some(1));
    assert_eq!(v["polars"]["error"]["line"], serde_json::Value::Null);
    let missing = std::fs::read_to_string(d.join("none.polars"))
        .unwrap_err()
        .to_string();
    assert_eq!(
        v["polars"]["error"]["message"],
        format!("can't read none.polars: {missing}")
    );
}

#[test]
fn solve_with_the_polars() {
    let d = scratch("solve");
    let (code, out) = check(
        &d,
        &[
            "check",
            "testcdcl-section.avl",
            "--polars",
            "section.polars",
            "--solve",
        ],
    );
    assert_eq!(code, Some(0));
    assert!(
        out.ends_with(&format!(
            "section.polars: 2 of 2 sections have a polar (2 polar tables)\n{SUMMARY}\
                 testcdcl-section.avl: solved 1 run case, 0 failed, 0 warnings\n"
        )),
        "{out}"
    );
    // A side file whose run case can't give Reynolds numbers fails the
    // solve (the run file's density is not an ISA one).
    let run = std::fs::read_to_string(d.join("testcdcl-section.run")).unwrap();
    std::fs::write(
        d.join("testcdcl-section.run"),
        run.replace(" density   =   1.22500 ", " density   =   9.00000 "),
    )
    .unwrap();
    let out = ravl(
        &d,
        &[
            "check",
            "testcdcl-section.avl",
            "--polars",
            "section.polars",
            "--solve",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stdout).contains("--polars needs an ISA density"),
        "{}{}",
        text(&out.stdout),
        text(&out.stderr)
    );
}

/// T1440, T1456, T1458: a side file with the `swept` line given with `--polars`
/// is solved with simple sweep theory (Kaishi's choice, 2026-12-20), so
/// `ravl solve` and `ravl check --solve` print no note about the line, and
/// a plain side file solves as before.
#[test]
fn swept_line_gets_no_note() {
    let d = scratch("swept-ignored");
    let side = std::fs::read_to_string(d.join("section.polars")).unwrap();
    std::fs::write(d.join("swept.polars"), format!("swept\n{side}")).unwrap();
    let noted = |out: &Output| text(&out.stderr).contains("swept line");
    let solve = |side: &str| {
        ravl(
            &d,
            &["solve", "testcdcl-section.avl", "--polars", side, "-q"],
        )
    };
    let (plain, swept) = (solve("section.polars"), solve("swept.polars"));
    assert_eq!(plain.status.code(), Some(0));
    assert_eq!(swept.status.code(), Some(0));
    assert!(!noted(&plain) && !noted(&swept));
    let checked = ravl(
        &d,
        &[
            "check",
            "testcdcl-section.avl",
            "--polars",
            "swept.polars",
            "--solve",
        ],
    );
    assert_eq!(checked.status.code(), Some(0));
    assert!(!noted(&checked));
    // T1458: the summary line names the sweep; a plain file's does not.
    assert!(
        text(&checked.stdout).ends_with(
            "testcdcl-section.avl: solved 1 run case, with simple sweep theory, 0 failed, 0 warnings\n"
        ),
        "{}",
        text(&checked.stdout)
    );
    let plain_check = ravl(
        &d,
        &[
            "check",
            "testcdcl-section.avl",
            "--polars",
            "section.polars",
            "--solve",
        ],
    );
    assert!(
        text(&plain_check.stdout)
            .ends_with("testcdcl-section.avl: solved 1 run case, 0 failed, 0 warnings\n")
    );
    std::fs::remove_dir_all(d).unwrap();
}
