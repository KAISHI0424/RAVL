//! T3033: `volar survey` and `volar pressures` with `--case all` or a list
//! and `--output DIR` write a file per run case, as `volar loads` does
//! (`loads_cases.rs`).
//!
//! - vanilla, every format: `DIR/vanilla_case<k>.EXT` is byte for byte what
//!   the single case prints, the files are listed in order on stdout, and
//!   there are no others; one that exists is refused without `--force`.
//! - Without `--output` several cases are refused with the exact message.
//! - tests/data/modefail: case 2's trim fails; it is named on stderr and
//!   left out, case 1's file is written, exit code 1 with the summary.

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

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-survey-cases-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

const LINE: &str = "--line=2,0,0.5:6,0,0.5:3";

/// Each command with a format, and its files' extension.
const FORMATS: [(&[&str], &str); 8] = [
    (&["survey", LINE], "txt"),
    (&["survey", LINE, "--csv"], "csv"),
    (&["survey", LINE, "--json"], "json"),
    (&["survey", LINE, "--vtk"], "vtk"),
    (&["pressures"], "csv"),
    (&["pressures", "--format", "avl"], "dat"),
    (&["pressures", "--format", "vtk"], "vtk"),
    (&["pressures", "--json"], "json"),
];

#[test]
fn every_format_gets_a_file_per_case() {
    let runs = runs_dir();
    for (k, (args, ext)) in FORMATS.iter().enumerate() {
        let dir = scratch(&format!("format{k}"));
        let d = dir.to_str().unwrap();
        // All five of the first two formats, a list of the others'.
        let (given, cases) = if k % 4 == 0 {
            ("all", vec![1, 2, 3, 4, 5])
        } else {
            ("3,1", vec![3, 1])
        };
        let several = [args, &["vanilla.avl", "--case", given, "-o", d][..]].concat();
        let out = volar(&runs, &several);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        assert_eq!(text(&out.stderr), "");
        let mut listed = String::new();
        let mut seen = Vec::new();
        for case in &cases {
            let file = dir.join(format!("vanilla_case{case}.{ext}"));
            let number = case.to_string();
            let one = [args, &["vanilla.avl", "--case", &number][..]].concat();
            let one = volar(&runs, &one);
            assert_eq!(one.status.code(), Some(0));
            assert_eq!(
                std::fs::read_to_string(&file).unwrap(),
                text(&one.stdout),
                "{args:?} case {case}"
            );
            assert!(!seen.contains(&one.stdout), "{args:?} case {case}");
            seen.push(one.stdout);
            listed.push_str(&format!("{}\n", file.display()));
        }
        assert_eq!(text(&out.stdout), listed);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), cases.len());

        let first = dir.join(format!("vanilla_case{}.{ext}", cases[0]));
        std::fs::write(&first, "old").unwrap();
        let again = volar(&runs, &several);
        assert_eq!(again.status.code(), Some(1));
        assert_eq!(text(&again.stdout), "");
        assert_eq!(
            text(&again.stderr),
            format!(
                "volar {}: can't write {}: it exists; add --force to replace it\n",
                args[0],
                first.display()
            )
        );
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "old");
        let forced = volar(&runs, &[&several[..], &["--force"]].concat());
        assert_eq!(forced.status.code(), Some(0));
        assert_eq!(std::fs::read(&first).unwrap(), seen[0]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn several_cases_need_a_folder() {
    for (args, ext) in FORMATS {
        for case in ["all", "1,2"] {
            let out = volar(
                &runs_dir(),
                &[args, &["vanilla.avl", "--case", case]].concat(),
            );
            assert_eq!(out.status.code(), Some(1), "{args:?}");
            assert_eq!(text(&out.stdout), "");
            let goes = if args[0] == "survey" {
                "survey goes"
            } else {
                "pressures go"
            };
            assert_eq!(
                text(&out.stderr),
                format!(
                    "volar {}: several run cases need --output DIR: each case's {goes} into \
                     DIR/NAME_case<k>.{ext}\n",
                    args[0]
                )
            );
        }
    }
}

#[test]
fn a_failed_trim_is_left_out() {
    let src = workspace_root().join("tests/data/modefail");
    let solve = volar(&src, &["solve", "fail.avl", "--case", "all", "-q"]);
    let why = text(&solve.stderr)
        .lines()
        .find_map(|l| l.strip_prefix("volar solve: skipped ").map(String::from))
        .unwrap();
    for (args, ext) in [FORMATS[0], FORMATS[4]] {
        let dir = scratch(args[0]);
        let common = [args, &["fail.avl", "--case"][..]].concat();
        let out = volar(
            &src,
            &[&common[..], &["all", "-o", dir.to_str().unwrap()]].concat(),
        );
        assert_eq!(out.status.code(), Some(1));
        let file = dir.join(format!("fail_case1.{ext}"));
        assert_eq!(text(&out.stdout), format!("{}\n", file.display()));
        let command = args[0];
        assert_eq!(
            text(&out.stderr),
            format!(
                "volar {command}: skipped {why}\n\
                 volar {command}: 1 of 2 run cases failed to trim and was skipped\n"
            )
        );
        let one = volar(&src, &[&common[..], &["1"]].concat());
        assert_eq!(std::fs::read(&file).unwrap(), one.stdout);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// `--state-from` holds one state, so it goes with one case.
#[test]
fn a_state_is_one_cases() {
    let args = ["survey", "vanilla.avl", LINE, "--case", "all"];
    let more = ["--state-from", "x.json", "-o", "d"];
    let out = volar(&runs_dir(), &[&args[..], &more].concat());
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "volar survey: --state-from reads one run case: give --case N (not a list or all)\n"
    );
}
