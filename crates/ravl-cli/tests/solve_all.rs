//! T704: `ravl solve --case all` runs every run case of a file in order,
//! one FT listing per case; a case that needs trim is named on stderr and
//! skipped, and the exit code is 1 when any was skipped.
//!
//! - Every sample with a `.run` file: the output equals the listings of
//!   the cases `--case N` runs, in order, and the skip lines name exactly
//!   the cases it refuses (all direct: exit 0; none direct: exit 1).
//! - A sample without a `.run` file: AVL's default case.
//! - A file with direct and trimmed cases (circle's case, a trimmed copy
//!   and a direct copy at another alpha): cases 1 and 3, case 2 named,
//!   exit 1, exact text.
//! - A `.run` file with no case; `--case` values that are neither a
//!   number from 1 nor `all` (exit 2).

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use ravl_testdata::runs_dir;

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

const POLICY: &str = "ravl solve runs only run cases whose variables are all set directly";

/// The lines of `ravl check`'s report that `ravl solve` also prints on
/// stderr (the .avl file's warnings and notes).
fn avl_warnings(dir: &Path, file: &str) -> String {
    text(&ravl(dir, &["check", file]).stdout)
        .lines()
        .filter(|l| {
            l.starts_with(&format!("{file}:"))
                && (l.contains(": warning: ") || l.contains(": note: "))
        })
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn every_sample_equals_its_single_cases() {
    let dir = runs_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let p = e.unwrap().path();
            let stem = p.file_stem()?.to_str()?.to_string();
            (p.extension()? == "run" && dir.join(format!("{stem}.avl")).exists()).then_some(stem)
        })
        .collect();
    names.sort();
    let (mut all_direct, mut none_direct) = (0, 0);
    for name in &names {
        let file = format!("{name}.avl");
        let warn = avl_warnings(&dir, &file);
        let all = ravl(&dir, &["solve", &file, "--case", "all"]);
        let (mut want_out, mut want_err, mut n, mut skipped) = (String::new(), warn.clone(), 0, 0);
        loop {
            n += 1;
            let one = ravl(&dir, &["solve", &file, "--case", &n.to_string()]);
            let err = text(&one.stderr)[warn.len()..].to_string();
            if err.contains("does not exist") {
                n -= 1;
                break;
            }
            if one.status.code() == Some(0) {
                want_out += &text(&one.stdout);
            } else {
                let why = err
                    .strip_prefix("ravl solve: ")
                    .and_then(|e| e.strip_suffix(&format!("; {POLICY}\n")))
                    .unwrap_or_else(|| panic!("{name} case {n}: {err}"));
                want_err += &format!("ravl solve: skipped {why}\n");
                skipped += 1;
            }
        }
        assert!(n > 0, "{name}");
        if skipped > 0 {
            want_err += &format!(
                "ravl solve: {skipped} of {n} run case{} need trim and {} skipped; {POLICY}\n",
                if n == 1 { "" } else { "s" },
                if skipped == 1 { "was" } else { "were" }
            );
        }
        assert_eq!(text(&all.stdout), want_out, "{name}");
        assert_eq!(text(&all.stderr), want_err, "{name}");
        assert_eq!(all.status.code(), Some(i32::from(skipped > 0)), "{name}");
        all_direct += usize::from(skipped == 0);
        none_direct += usize::from(skipped == n);
    }
    assert_eq!(names.len(), 16);
    // circle, square, test, ttest run their only case; the other 12 need
    // trim in every case.
    assert_eq!((all_direct, none_direct), (4, 12));
}

#[test]
fn without_a_run_file_the_default_case() {
    let dir = runs_dir();
    let all = ravl(&dir, &["solve", "testdes.avl", "--case", "all"]);
    let one = ravl(&dir, &["solve", "testdes.avl"]);
    assert_eq!(all.status.code(), Some(0));
    assert_eq!(all.stdout, one.stdout);
    assert_eq!(text(&all.stderr), "");
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ravl-solve-all-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy(runs_dir().join("circle.avl"), d.join("circle.avl")).unwrap();
    d
}

#[test]
fn direct_and_trimmed_cases() {
    let dir = scratch("mixed");
    let one = std::fs::read_to_string(runs_dir().join("circle.run"))
        .unwrap()
        .replace("\r\n", "\n");
    assert!(one.contains(" alpha        ->  alpha       =   5.72958    \n"));
    let case = |n: usize, alpha_line: &str, alpha: &str| {
        one.replace("Run case  1:", &format!("Run case  {n}:"))
            .replace(
                " alpha        ->  alpha       =   5.72958    \n",
                alpha_line,
            )
            .replace(
                " alpha     =   5.729578",
                &format!(" alpha     =   {alpha}"),
            )
    };
    let run = case(
        1,
        " alpha        ->  alpha       =   5.72958    \n",
        "5.729578",
    ) + &case(
        2,
        " alpha        ->  CL          =   0.30000    \n",
        "5.729578",
    ) + &case(
        3,
        " alpha        ->  alpha       =   2.00000    \n",
        "2.000000",
    );
    std::fs::write(dir.join("circle.run"), run).unwrap();
    let all = ravl(&dir, &["solve", "circle.avl", "--case", "all"]);
    let c1 = ravl(&dir, &["solve", "circle.avl", "--case", "1"]);
    let c3 = ravl(&dir, &["solve", "circle.avl", "--case", "3"]);
    assert_eq!(c1.status.code(), Some(0));
    assert_eq!(c3.status.code(), Some(0));
    assert_ne!(c1.stdout, c3.stdout);
    assert!(text(&c3.stdout).contains("  Alpha =   2.00000 "));
    assert_eq!(text(&all.stdout), text(&c1.stdout) + &text(&c3.stdout));
    assert_eq!(
        text(&all.stderr),
        format!(
            "ravl solve: skipped run case 2 of circle.run needs trim (alpha is set by CL)\n\
             ravl solve: 1 of 3 run cases need trim and was skipped; {POLICY}\n"
        )
    );
    assert_eq!(all.status.code(), Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_cases_and_bad_values() {
    let dir = scratch("empty");
    std::fs::write(dir.join("circle.run"), "\n").unwrap();
    let out = ravl(&dir, &["solve", "circle.avl", "--case", "all"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        text(&out.stderr),
        "ravl solve: circle.run holds no run cases\n"
    );
    for bad in ["--case=All", "--case=0", "--case=", "--case=1,2"] {
        let out = ravl(&dir, &["solve", "circle.avl", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(
            text(&out.stderr).contains("must be a whole number from 1 up, or all"),
            "{bad}: {}",
            text(&out.stderr)
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
