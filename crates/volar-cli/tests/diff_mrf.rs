//! T718: `volar diff-mrf A B [--tol X]` compares two MRF files as VOLAR's
//! tests compare its MRF output with AVL's.
//!
//! VOLAR's own MRF writer (T102) isn't done yet, so these tests use AVL's
//! reference MRF files (`reference/outputs/<case>/mrf`) and edited copies:
//!
//! - every reference file against itself, and against a CRLF copy: exit 0,
//!   exact output with its line and number counts (counted here
//!   independently of the program);
//! - every vanilla file with each number's last digit moved: exit 0 at
//!   `--tol 1e-10`, and the worst difference is the largest step (up to
//!   rounding);
//! - one number moved by 1e-6: the exact worst-line message, exit 1 at
//!   `--tol 1e-10` and `1e-7`, exit 0 at the default 1e-6;
//! - a missing line, a changed label and a moved number field: exact
//!   messages, exit 1; a file that can't be read: exit 1; a bad `--tol`:
//!   exit 2.

use std::path::{Path, PathBuf};
use std::process::Output;

use assert_cmd::Command;
use volar_testdata::outputs_dir;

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

fn mrf_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for case in std::fs::read_dir(outputs_dir()).unwrap() {
        let dir = case.unwrap().path().join("mrf");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for f in rd {
                out.push(f.unwrap().path());
            }
        }
    }
    out.sort();
    out
}

/// The ES23.15 fields of a line, found byte by byte: a sign or blank, a
/// digit, `.`, 15 digits, `E`, a sign and 2 digits.
fn fields(line: &str) -> Vec<(usize, f64)> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let is = |i: usize, f: &dyn Fn(u8) -> bool| b.get(i).is_some_and(|&c| f(c));
    let digit = |c: u8| c.is_ascii_digit();
    let mut i = 0;
    while i + 22 <= b.len() {
        let ok = is(i + 1, &digit)
            && is(i + 2, &|c| c == b'.')
            && (i + 3..i + 18).all(|k| is(k, &digit))
            && is(i + 18, &|c| c == b'E')
            && is(i + 19, &|c| c == b'+' || c == b'-')
            && is(i + 20, &digit)
            && is(i + 21, &digit);
        if ok {
            let start = i - 1;
            out.push((start, line[start..start + 23].trim().parse().unwrap()));
            i += 22;
        } else {
            i += 1;
        }
    }
    out
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-diff-mrf-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn every_reference_file_agrees_with_itself() {
    let files = mrf_files();
    // 54 files at the first run case, 22 at the sideslipped state (T390),
    // 20 at run case 2 of bd and supra (T727), 11 of hers-zsym05 (T724).
    assert_eq!(files.len(), 107);
    let dir = scratch("self");
    for f in &files {
        let t = std::fs::read_to_string(f).unwrap().replace("\r\n", "\n");
        let lines = t.lines().count();
        let numbers: usize = t.lines().map(|l| fields(l).len()).sum();
        assert!(numbers > 0, "{}", f.display());
        let p = f.to_str().unwrap();
        let out = volar(&dir, &["diff-mrf", p, p, "--tol=0"]);
        assert_eq!(out.status.code(), Some(0), "{p}");
        assert_eq!(
            text(&out.stdout),
            format!(
                "every number is equal\n{p} and {p} agree to 0e0: {lines} lines, {numbers} numbers\n"
            )
        );
        assert_eq!(text(&out.stderr), "");
        let crlf = dir.join("crlf.txt");
        std::fs::write(&crlf, t.replace('\n', "\r\n")).unwrap();
        let out = volar(&dir, &["diff-mrf", "crlf.txt", p, "--tol=0"]);
        assert_eq!(out.status.code(), Some(0), "{p}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `line` with the number at `start` replaced by `v` in ES23.15.
fn put(line: &str, start: usize, v: f64) -> String {
    let s = format!("{v:.15E}");
    let (m, e) = s.split_once('E').unwrap();
    let e: i32 = e.parse().unwrap();
    let sign = if e < 0 { '-' } else { '+' };
    let f = format!("{:>23}", format!("{m}E{sign}{:02}", e.abs()));
    format!("{}{f}{}", &line[..start], &line[start + 23..])
}

#[test]
fn last_digit_noise_agrees_to_1e_10() {
    let dir = scratch("noise");
    for f in mrf_files() {
        if !f.parent().unwrap().ends_with("vanilla/mrf") {
            continue;
        }
        let t = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
        // Each number moves by one unit in its 16th digit; the largest
        // relative step (on its line, against at least 1) is the worst.
        let mut best = (0.0f64, 0usize);
        let noisy: String = t
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let fs = fields(l);
                let peak = fs.iter().fold(1.0f64, |m, x| m.max(x.1.abs()));
                let mut l = l.to_string();
                for (start, v) in &fs {
                    let ulp16 = if *v == 0.0 {
                        0.0
                    } else {
                        10f64.powi(v.abs().log10().floor() as i32 - 15)
                    };
                    let step = ulp16 / peak;
                    if step > best.0 * (1.0 + 1e-9) {
                        best = (step, i + 1);
                    }
                    l = put(&l, *start, v + ulp16.copysign(*v));
                }
                l + "\n"
            })
            .collect();
        std::fs::write(dir.join("noisy.txt"), noisy).unwrap();
        let p = f.to_str().unwrap();
        let out = volar(&dir, &["diff-mrf", "noisy.txt", p, "--tol", "1e-10"]);
        assert_eq!(out.status.code(), Some(0), "{p}");
        let o = text(&out.stdout);
        let first = o.lines().next().unwrap();
        // The 16th digit's step, rounded through ES23.15 and f64, is the
        // largest difference up to rounding.
        let err: f64 = first
            .split(", ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(
            err > 0.5 * best.0 && err < 2.0 * best.0,
            "{p}: {first} vs {:e} (line {})",
            best.0,
            best.1
        );
        assert!(o.ends_with(&format!(
            "noisy.txt and {p} agree to 1e-10: {} lines, {} numbers\n",
            t.lines().count(),
            t.lines().map(|l| fields(l).len()).sum::<usize>()
        )));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_number_moved_by_1e_6() {
    let dir = scratch("moved");
    let reference = outputs_dir().join("vanilla/mrf/fs-1.txt");
    let t = std::fs::read_to_string(&reference)
        .unwrap()
        .replace("\r\n", "\n");
    let mut lines: Vec<String> = t.lines().map(str::to_string).collect();
    assert!(lines[10].starts_with("  4.079215610874227E+00 "));
    lines[10] = put(&lines[10], 0, 4.079215610874227 + 1e-6);
    assert!(lines[10].starts_with("  4.079216610874227E+00 "));
    std::fs::write(dir.join("moved.txt"), lines.join("\n") + "\n").unwrap();
    std::fs::copy(&reference, dir.join("avl.txt")).unwrap();
    let worst =
        "line 11: 4.079216610874227e0 vs 4.079215610874227e0, 2.45e-7 of the line's largest\n";
    for (tol, code, verb) in [
        (None, 0, "agree to 1e-6"),
        (Some("1e-7"), 1, "differ by more than 1e-7"),
        (Some("1e-10"), 1, "differ by more than 1e-10"),
    ] {
        let mut args = vec!["diff-mrf", "moved.txt", "avl.txt"];
        if let Some(t) = tol {
            args.extend(["--tol", t]);
        }
        let out = volar(&dir, &args);
        assert_eq!(out.status.code(), Some(code), "{tol:?}");
        assert_eq!(
            text(&out.stdout),
            format!("{worst}moved.txt and avl.txt {verb}: 88 lines, 640 numbers\n")
        );
        assert_eq!(text(&out.stderr), "");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn layout_errors() {
    let dir = scratch("layout");
    let reference = outputs_dir().join("vanilla/mrf/fs-1.txt");
    let t = std::fs::read_to_string(&reference)
        .unwrap()
        .replace("\r\n", "\n");
    std::fs::write(dir.join("avl.txt"), &t).unwrap();
    let lines: Vec<&str> = t.lines().collect();
    let with = |i: usize, new: Option<String>| -> String {
        let mut v: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
        match new {
            Some(n) => v[i] = n,
            None => {
                v.remove(i);
            }
        }
        v.join("\n") + "\n"
    };
    assert!(lines[2].contains("X fwd"));
    let row = lines[10];
    let cases = [
        (
            with(40, None),
            "a.txt has 87 lines, avl.txt has 88\n".to_string(),
        ),
        (
            with(2, Some(lines[2].replacen("X fwd", "X aft", 1))),
            format!(
                "line 3: the text differs\n< {}\n> {}\n",
                lines[2].replacen("X fwd", "X aft", 1),
                lines[2]
            ),
        ),
        (
            with(10, Some(format!(" {row}"))),
            format!("line 11: the numbers stand at different places\n<  {row}\n> {row}\n"),
        ),
    ];
    for (a, want) in cases {
        std::fs::write(dir.join("a.txt"), a).unwrap();
        let out = volar(&dir, &["diff-mrf", "a.txt", "avl.txt"]);
        assert_eq!(out.status.code(), Some(1), "{want}");
        assert_eq!(text(&out.stdout), want);
        assert_eq!(text(&out.stderr), "");
    }
    // Files that can't be read, and bad tolerances.
    let out = volar(&dir, &["diff-mrf", "missing.txt", "avl.txt"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert!(
        text(&out.stderr).starts_with("volar diff-mrf: can't read missing.txt: "),
        "{}",
        text(&out.stderr)
    );
    for bad in ["--tol=-1", "--tol=nan", "--tol=inf", "--tol=x"] {
        let out = volar(&dir, &["diff-mrf", "avl.txt", "avl.txt", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(
            text(&out.stderr).contains("must be a finite number from 0 up"),
            "{bad}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
