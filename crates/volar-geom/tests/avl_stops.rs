//! T311: the scenario and sample files AVL 3.52 does not load. For every file
//! `tests/data/load-summary.txt` has no summary for (AVL stopped, crashed or
//! hung before it), VOLAR's loader (the one `Mesh::from_avl` and `volar check`
//! start from) refuses the file, apart from the pinned files where VOLAR
//! deliberately reads on. Each refusal agrees with AVL's own log for the
//! file's folder (`tests/data/avl-quirks/<folder>.txt`):
//! - a refusal that quotes AVL's stop text (`AVL 3.52 prints "..." and
//!   stops`) quotes text that AVL printed for that file;
//! - where AVL's log gives the line it failed on (`error N`, `read-error N`,
//!   `** Read error on line N`), VOLAR refuses on the same line;
//! - every other refusal is a file AVL's log says it never finished loading.
//!
//! (`strip_counts.rs` covers the files AVL loads: VOLAR's mesh has AVL's
//! strip and vortex counts on every one of them.)

use std::collections::BTreeMap;
use std::path::PathBuf;

use volar_geom::input::load_avl_bytes;
use volar_testdata::workspace_root;

/// The files `load-summary.txt` lists, each with whether AVL printed its
/// summary.
fn summaries() -> BTreeMap<String, bool> {
    let text = std::fs::read_to_string(workspace_root().join("tests/data/load-summary.txt"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut out = BTreeMap::new();
    let mut current = None;
    for line in text.lines().skip(1) {
        if let Some(name) = line.strip_prefix("== ") {
            assert!(out.insert(name.to_string(), false).is_none(), "{name}");
            current = Some(name.to_string());
        } else {
            *out.get_mut(current.as_ref().unwrap()).unwrap() = true;
        }
    }
    out
}

fn path_of(name: &str) -> PathBuf {
    match name.strip_prefix("runs/") {
        Some(rest) => workspace_root().join("reference/avl-3.52/runs").join(rest),
        None => workspace_root().join("tests/data/avl-quirks").join(name),
    }
}

/// What AVL's log for `name`'s folder says about it: the text after
/// `<stem> ` on each of its lines (empty when the folder has no log).
fn log_lines(name: &str) -> Vec<String> {
    let (folder, file) = name.split_once('/').unwrap();
    let stem = file.strip_suffix(".avl").unwrap();
    let log = workspace_root().join(format!("tests/data/avl-quirks/{folder}.txt"));
    let Ok(bytes) = std::fs::read(&log) else {
        return Vec::new();
    };
    // Logs may hold AVL's raw (Latin-1) bytes.
    let text: String = bytes.iter().map(|&b| b as char).collect();
    text.replace("\r\n", "\n")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix(stem)?.strip_prefix(' '))
        .map(str::to_string)
        .collect()
}

/// A log entry's words, hex-coded text decoded (some logs write AVL's
/// output as hex so that blanks and raw bytes survive).
fn decoded(entry: &str) -> String {
    entry
        .split(' ')
        .map(|w| {
            let hex = w.len() >= 8
                && w.len() % 2 == 0
                && w.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
            if hex {
                (0..w.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&w[i..i + 2], 16).unwrap() as char)
                    .collect()
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Text without blanks, tabs or the ` | ` that logs put between AVL's lines.
fn squeezed(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != '|')
        .collect()
}

/// The line AVL's log says it failed on, if it says.
fn failed_line(entry: &str) -> Option<usize> {
    let n = entry
        .strip_prefix("error ")
        .or_else(|| entry.strip_prefix("read-error "))
        .or_else(|| entry.split("Read error on line").nth(1))?;
    n.split_whitespace().next()?.parse().ok()
}

/// Log entries that say AVL did not finish loading.
fn not_loaded(entry: &str) -> bool {
    ["error ", "read-error ", "stop", "hangs", "crashes", "runtime-error", "exits"]
        .iter()
        .any(|p| entry.starts_with(p))
        || entry.contains("Read error on line")
        || entry.contains("Fortran runtime error")
        // ainput.f STOPs right after printing it.
        || entry.contains("*** Bad control data line:")
}

#[test]
fn files_avl_stops_on_are_refused_like_avl() {
    let (mut quoted, mut lines, mut other) = (0, 0, 0);
    let (mut reads_on, mut unlogged) = (Vec::new(), Vec::new());
    let mut bad = Vec::new();
    for (name, summary) in summaries() {
        if summary {
            continue;
        }
        let path = path_of(&name);
        let bytes = std::fs::read(&path).unwrap();
        let log = log_lines(&name);
        let Err(e) = load_avl_bytes(&bytes, path.parent().unwrap()) else {
            reads_on.push(name);
            continue;
        };
        if log.is_empty() {
            unlogged.push(format!("{name}: {}", e.message));
            continue;
        }
        let decoded: Vec<String> = log.iter().map(|l| decoded(l)).collect();
        if let Some(text) = e.message.split(" prints \"").nth(1) {
            let text = text.split("\" and stops").next().unwrap();
            let found = decoded.iter().any(|l| squeezed(l).contains(&squeezed(text)))
                // stop-order/ logs name the spanwise stop by its kind.
                || (log == ["stops spanwise"] && text.contains("Cannot adjust spanwise spacing"));
            if !found {
                bad.push(format!("{name}: quotes {text:?}; AVL's log: {log:?}"));
            }
            quoted += 1;
        }
        if let Some(n) = log.iter().find_map(|l| failed_line(l)) {
            if e.line != n {
                bad.push(format!(
                    "{name}: refused on line {}, AVL failed on {n}: {}",
                    e.line, e.message
                ));
            }
            lines += 1;
        } else if !e.message.contains(" prints \"") {
            if !decoded.iter().any(|l| not_loaded(l)) {
                bad.push(format!(
                    "{name}: refused ({}), AVL's log: {log:?}",
                    e.message
                ));
            }
            other += 1;
        }
    }
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
    println!("{quoted} quote AVL, {lines} on AVL's line, {other} other");
    // VOLAR warns and reads every point where AVL's READBL stops on more than
    // 300 (T202's decision).
    assert_eq!(
        reads_on,
        [
            "point-limits/p_afile_301.avl",
            "point-limits/p_afile_500.avl",
            "point-limits/p_afile_501.avl",
            "point-limits/p_airfoil_300.avl",
            "point-limits/p_airfoil_301.avl",
            "point-limits/p_airfoil_500.avl",
            "point-limits/p_airfoil_501.avl",
            "point-limits/p_bfile_301.avl",
            "point-limits/p_bfile_500.avl",
            "point-limits/p_bfile_501.avl",
        ]
    );
    // The one refusal in a folder without an AVL log: T260's z14 (its
    // test, `sym_images.rs`, pins AVL's "Cannot duplicate body" text).
    assert_eq!(
        unlogged,
        [
            "sym-images/z14_body_ydup0_translate_minus_zero.avl: cannot duplicate body 'Pod' on the symmetry plane"
        ]
    );
    assert_eq!((quoted, lines, other), (67, 100, 31));
}
