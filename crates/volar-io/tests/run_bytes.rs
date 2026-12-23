//! T233: `.run` files read as bytes, like `.avl` files (T196). Every
//! scenario in `tests/data/run-bytes/` (a `.avl` file and its `.run` file,
//! Latin-1 or UTF-8) was run through the reference AVL 3.52 at start-up
//! (`run.sh`, log `tests/data/run-bytes.txt`). Loading each with
//! `volar_io::case::load` gives AVL's run-case titles (as the file's bytes),
//! AVL's "Ignoring unrecognized" messages and AVL's read errors. Where AVL's
//! 40-byte title cut splits a UTF-8 character, AVL prints the character's
//! first bytes; VOLAR drops them (they are not text), and nothing else.

use volar_io::case::{RunFile, load};
use volar_io::run::names::RunNames;
use volar_io::run::read::{RunGetError, RunGetReport, RunTables, read_run, read_run_bytes};
use volar_testdata::workspace_root;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// Text from a run report as the file's bytes.
fn raw(text: &str, report: &RunGetReport) -> Vec<u8> {
    if report.latin1 {
        volar_io::text::latin1_bytes(text).unwrap()
    } else {
        text.as_bytes().to_vec()
    }
}

#[derive(Default, Debug)]
struct Avl {
    titles: Vec<(usize, Option<Vec<u8>>)>,
    says: Vec<Vec<u8>>,
    read_error: Option<usize>,
}

#[test]
fn run_files_read_like_avl() {
    let root = workspace_root().join("tests/data");
    let log = std::fs::read_to_string(root.join("run-bytes.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut avl: std::collections::BTreeMap<String, Avl> = Default::default();
    for line in log.lines().filter(|l| !l.starts_with('#')) {
        let mut w = line.split(' ');
        let (name, kind) = (w.next().unwrap(), w.next().unwrap());
        let e = avl.entry(name.to_string()).or_default();
        match kind {
            "title" => {
                let i: usize = w.next().unwrap().parse().unwrap();
                let t = w.next().unwrap();
                e.titles.push((i, (t != "unset").then(|| hex(t))));
            }
            "says" => e.says.push(hex(w.next().unwrap())),
            "read-error" => e.read_error = Some(w.next().unwrap().parse().unwrap()),
            _ => panic!("{line}"),
        }
    }
    let dir = root.join("run-bytes");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".avl").map(str::to_string))
        .collect();
    files.sort();
    assert_eq!(files, avl.keys().cloned().collect::<Vec<_>>());
    let (mut latin1, mut cut, mut titles) = (0, 0, 0);
    for (name, want) in &avl {
        let case = load(&dir.join(format!("{name}.avl"))).unwrap();
        match (&case.run, want.read_error) {
            (RunFile::ReadError { report, .. }, Some(n)) => {
                assert!(
                    matches!(report.error, Some(RunGetError::ReadError { line, .. }) if line == n),
                    "{name}: {report:?}"
                );
                latin1 += usize::from(report.latin1);
            }
            (RunFile::Read { tables, report }, None) => {
                latin1 += usize::from(report.latin1);
                assert_eq!(tables.nrun, want.titles.len(), "{name}");
                for (i, t) in &want.titles {
                    let got = tables.titles[i - 1].as_deref().map(|s| raw(s, report));
                    match (got, t) {
                        (None, None) => {}
                        (Some(got), Some(t)) => {
                            // AVL's bytes, apart from a cut UTF-8 character.
                            let tail = t.strip_prefix(got.as_slice()).unwrap_or_else(|| {
                                panic!("{name} case {i}: {got:x?} vs AVL {t:x?}")
                            });
                            if !tail.is_empty() {
                                assert!(!report.latin1, "{name}");
                                let e = std::str::from_utf8(t).unwrap_err();
                                assert_eq!(
                                    (e.valid_up_to(), e.error_len()),
                                    (got.len(), None),
                                    "{name}"
                                );
                                cut += 1;
                            }
                            titles += 1;
                        }
                        (got, t) => panic!("{name} case {i}: {got:?} vs AVL {t:?}"),
                    }
                }
                let says: Vec<Vec<u8>> = report.messages.iter().map(|m| raw(m, report)).collect();
                assert_eq!(says, want.says, "{name}");
            }
            (run, _) => panic!("{name}: {run:?}"),
        }
    }
    // 12 scenarios: 7 Latin-1 .run files, 2 cut UTF-8 titles, 12 titles set.
    assert_eq!((avl.len(), latin1, cut, titles), (12, 7, 2, 12));
}

/// For UTF-8 text, reading the bytes is reading the text (as before T233),
/// on every sample `.run` file and on hand cases.
#[test]
fn utf8_files_read_as_before() {
    let runs = workspace_root().join("reference/avl-3.52/runs");
    let mut n = 0;
    for e in std::fs::read_dir(&runs).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "run") {
            continue;
        }
        let bytes = std::fs::read(&p).unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        same(text, &[b"elevator", b"aileron", b"rudder"]);
        n += 1;
    }
    assert_eq!(n, 16);
    for text in [
        "",
        "\n",
        " Run case  1: \u{e9}t\u{e9}\r\n alpha -> alpha = 1\r\n",
        " Run case  2: x\n fl\u{e9}p -> fl\u{e9}p = 3\n p\u{e9}r = 1",
    ] {
        same(text, &["fl\u{e9}p".as_bytes()]);
    }
}

fn same(text: &str, controls: &[&[u8]]) {
    let names = RunNames::new(controls);
    let (mut a, mut b) = (
        RunTables::zeroed(controls.len()),
        RunTables::zeroed(controls.len()),
    );
    let ra = read_run(text, &names, &mut a);
    let rb = read_run_bytes(text.as_bytes(), &names, &mut b);
    assert_eq!(ra, rb, "{text:?}");
    assert_eq!(a, b, "{text:?}");
    assert!(!rb.latin1);
}
