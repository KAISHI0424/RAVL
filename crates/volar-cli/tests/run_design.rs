//! T1261: `volar run --design NAME=VAL` solves every run case with the
//! design variables' changes (AVL's DELDES), as `volar solve --design`.
//!
//! - A temp copy `twist.avl` of testcdcl-section with a `DESIGN twist 1.0`
//!   line on its tip section and a two-case `twist.run` (tests/data/polars'
//!   section.run, the second case at alpha 2): the text and the JSON of
//!   `volar run twist.run --design twist=2` equal `volar solve twist.avl
//!   --case all --design twist=2`'s byte for byte, and differ from the
//!   plain run's; `twist=0` equals the plain run.
//! - An unknown name is one error line listing the design variables.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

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

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = volar(dir, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?}: {}",
        text(&out.stderr)
    );
    text(&out.stdout)
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-run-design-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    // Windows checks text files out with CRLF line ends.
    let avl = std::fs::read_to_string(runs_dir().join("testcdcl-section.avl"))
        .unwrap()
        .replace("\r\n", "\n");
    let tip = "1.000   2.75   0.000   0.708    0.     0         0.0\n";
    assert_eq!(avl.matches(tip).count(), 1);
    std::fs::write(
        d.join("twist.avl"),
        avl.replace(tip, &format!("{tip}DESIGN\ntwist 1.0\n")),
    )
    .unwrap();
    let one =
        std::fs::read_to_string(workspace_root().join("tests/data/polars/section.run")).unwrap();
    let two = one.replace("Run case  1:", "Run case  2:").replace(
        " alpha        ->  alpha       =   5.72958",
        " alpha        ->  alpha       =   2.00000",
    );
    assert_ne!(one, two);
    std::fs::write(d.join("twist.run"), format!("{one}{two}")).unwrap();
    d
}

#[test]
fn every_case_is_solved_with_the_changes() {
    let d = scratch("cases");
    for json in [false, true] {
        let with = |args: &[&str]| -> Vec<String> {
            let mut v: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
            if json {
                v.push("--json".into());
            }
            v
        };
        let run = |extra: &[&str]| {
            let args = with(&[&["run", "twist.run"][..], extra].concat());
            ok(&d, &args.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let solve = |extra: &[&str]| {
            let args = with(&[&["solve", "twist.avl", "--case", "all"][..], extra].concat());
            ok(&d, &args.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let plain = run(&[]);
        assert_eq!(plain, solve(&[]), "json {json}");
        let got = run(&["--design", "twist=2"]);
        assert_eq!(got, solve(&["--design", "twist=2"]), "json {json}");
        assert_ne!(got, plain, "json {json}");
        assert_eq!(run(&["--design", "twist=0"]), plain, "json {json}");
    }
    // The JSON holds both run cases.
    let v: serde_json::Value = serde_json::from_str(&ok(
        &d,
        &["run", "twist.run", "--json", "--design", "twist=2"],
    ))
    .unwrap();
    assert_eq!(v["cases"].as_array().unwrap().len(), 2);
}

#[test]
fn unknown_design_names_are_refused() {
    let d = scratch("unknown");
    let out = volar(&d, &["run", "twist.run", "--design", "camber=1"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "volar run: --design camber=1: twist.avl has no design variable named \"camber\" \
         (its design variables: twist)\n"
    );
}
