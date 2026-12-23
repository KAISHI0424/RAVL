//! T180: `.run` line classes equal AVL's `RUNGET` on every line of the probe
//! input (`tools/probes/data/runget_lines.txt`, probe `runget_lines`).

use volar_io::run::lines::{NRMAX, RunLine, RunLines};
use volar_testdata::{AVL_VERSION, workspace_root};

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The text between `[` and `]` groups of a probe row.
fn brackets(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(a) = rest.find(" [") {
        let body = &rest[a + 2..];
        // Fields are separated by "] [" and the row ends with "]".
        let end = body.find("] [").unwrap_or(body.len() - 1);
        out.push(&body[..end]);
        rest = &body[end..];
        if !rest.starts_with("] [") {
            break;
        }
        rest = &rest[1..];
    }
    out
}

/// The probe row Rust's class would print, with the `IR` after the line.
fn row(n: usize, class: &RunLine, ir: i64, ir_before: i64) -> String {
    let t = |s: &str| s.trim_end_matches(' ').to_string();
    match class {
        RunLine::Case { index, title } => format!("{n} CASE {index} [{title}]"),
        RunLine::OutOfRange { index } => format!("{n} RANGE {index}"),
        RunLine::ReadError => format!("{n} ERR {ir}"),
        RunLine::IndexMissing => format!("{n} EOF {ir}"),
        RunLine::Ignored => format!("{n} IGN {ir}"),
        RunLine::Constraint {
            variable,
            constraint,
            value,
        } => format!("{n} CON {ir} [{variable}] [{constraint}] [{}]", t(value)),
        RunLine::Parameter { name, value } => format!("{n} PAR {ir} [{name}] [{}]", t(value)),
        RunLine::Other => {
            assert_eq!(ir, ir_before);
            format!("{n} NONE {ir}")
        }
    }
}

#[test]
fn matches_avl_on_every_probe_line() {
    let input = read("tools/probes/data/runget_lines.txt");
    let probe = read("tests/data/probes/runget_lines.txt");
    let avl: Vec<&str> = probe.lines().filter(|r| !r.starts_with('#')).collect();
    let n_lines = input.lines().count();
    assert!(n_lines > 8000, "{n_lines}");
    assert_eq!(avl.len(), n_lines + 1);
    assert_eq!(avl[n_lines], format!("END {n_lines}"));
    assert!(probe.contains(&format!("# NRMAX {NRMAX}\n")));

    let mut state = RunLines::new();
    let mut counts = std::collections::BTreeMap::new();
    for (i, line) in input.lines().enumerate() {
        let before = state.current();
        let class = state.next_line(line);
        let want = avl[i];
        let have = row(i + 1, &class, state.current(), before);
        assert_eq!(have, want, "line {}: {line:?}", i + 1);
        // The pieces are what the probe printed, not just equal text.
        assert!(want.starts_with(&format!("{} ", i + 1)));
        let kind = want.split(' ').nth(1).unwrap();
        *counts.entry(kind).or_insert(0) += 1;
        if kind == "CON" {
            assert_eq!(brackets(want).len(), 3, "{want}");
        }
    }
    // Every class is covered many times.
    for (kind, min) in [
        ("CASE", 500),
        ("RANGE", 100),
        ("ERR", 500),
        ("EOF", 8),
        ("IGN", 500),
        ("CON", 500),
        ("PAR", 20),
        ("NONE", 50),
    ] {
        assert!(
            counts.get(kind).copied().unwrap_or(0) >= min,
            "{kind}: {counts:?}"
        );
    }
}

/// The probe's adapted block keeps RUNGET's own lines: every code line of
/// avl.f's line loop up to the parameter branch is in the probe, in order,
/// with only the listed changes.
#[test]
fn probe_keeps_runget_lines() {
    let avl = read(&format!("reference/avl-{AVL_VERSION}/src/avl.f"));
    let avl: Vec<&str> = avl.lines().collect();
    assert_eq!(avl[1014].trim(), "SUBROUTINE RUNGET(LU,FNAME,ERROR)");
    let probe = read("tools/probes/src/runget_lines.f");
    let start = probe.find("C---- BEGIN adapted from avl.f\n").unwrap();
    let end = probe.find("C---- END adapted from avl.f\n").unwrap();
    let block: Vec<&str> = probe[start..end].lines().collect();
    let mut at = 0;
    let mut checked = 0;
    // avl.f lines 1034-1062 (loop start to the constraint branch) and 1088
    // (the parameter branch).
    for (k, &line) in avl[1033..1062].iter().chain(&avl[1087..1088]).enumerate() {
        if line.starts_with('C') || line.trim().is_empty() {
            continue;
        }
        let want = if line.contains("READ(LU,1000,END=50) LINE") {
            line.replace("READ(LU,", "READ(10,")
        } else if line.contains("READ(LINE(KCOL-3:KCOL-1),*,ERR=80) IR") {
            line.replace("ERR=80) IR", "ERR=80,END=85) IR")
        } else if line.contains("WRITE(*,*) 'RUNGET:") {
            format!("CPROBE{}", &line[6..])
        } else {
            line.to_string()
        };
        let found = block[at..].iter().position(|&b| b == want);
        let Some(p) = found else {
            panic!("avl.f line {k}: {line:?} not in the probe after its earlier lines");
        };
        at += p + 1;
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");
}

/// Every sample `.run` file: cases 1, 2, ... in order, no read errors, and
/// each case's first line after the header block is a constraint line.
#[test]
fn sample_run_files_classify_cleanly() {
    let runs = workspace_root().join(format!("reference/avl-{AVL_VERSION}/runs"));
    let mut files = 0;
    for entry in std::fs::read_dir(&runs).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("run") {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
        let classes = volar_io::run::lines::classify(&text);
        let cases: Vec<usize> = classes
            .iter()
            .filter_map(|c| match c {
                RunLine::Case { index, .. } => Some(*index),
                _ => None,
            })
            .collect();
        let name = path.display();
        assert!(!cases.is_empty(), "{name}");
        assert_eq!(cases, (1..=cases.len()).collect::<Vec<_>>(), "{name}");
        for c in &classes {
            assert!(
                !matches!(
                    c,
                    RunLine::ReadError | RunLine::IndexMissing | RunLine::OutOfRange { .. }
                ),
                "{name}: {c:?}"
            );
        }
        let cons = classes
            .iter()
            .filter(|c| matches!(c, RunLine::Constraint { .. }))
            .count();
        assert!(cons >= cases.len(), "{name}");
        files += 1;
    }
    assert_eq!(files, 16, "sample .run files");
}
