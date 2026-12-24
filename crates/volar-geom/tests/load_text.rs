//! T1056: the text AVL prints while it reads a `.avl` file
//! (`volar_geom::input::load_avl_text`).
//!
//! - `tests/data/startup/load-text.txt` holds what the reference AVL 3.52
//!   printed from ` Reading file:` to the counts for the 402 scenario files
//!   of `tests/data` it loads (README there). Every one VOLAR has the whole
//!   text of equals it byte for byte; the ones it says it has not (a spline
//!   message, an array limit, a body built from an earlier file's points)
//!   really differ, and the three VOLAR refuses are named.
//! - Every sample's own log (`reference/outputs`) holds its text.

use std::collections::BTreeMap;

use volar_geom::input::load_avl_text;
use volar_testdata::{runs_dir, workspace_root};

/// `=== <path> <length>\n<text>\n` records.
fn records(all: &[u8]) -> Vec<(String, &[u8])> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < all.len() {
        let end = at + all[at..].iter().position(|&b| b == b'\n').unwrap();
        let head = std::str::from_utf8(&all[at..end]).unwrap();
        let (path, n) = head.strip_prefix("=== ").unwrap().rsplit_once(' ').unwrap();
        let n: usize = n.parse().unwrap();
        out.push((path.to_string(), &all[end + 1..end + 1 + n]));
        assert_eq!(all[end + 1 + n], b'\n', "{path}");
        at = end + 2 + n;
    }
    out
}

/// The first line where the two texts differ.
fn first_difference(avl: &[u8], volar: &[u8]) -> String {
    let (a, v) = (String::from_utf8_lossy(avl), String::from_utf8_lossy(volar));
    for (k, pair) in a.split('\n').zip(v.split('\n')).enumerate() {
        if pair.0 != pair.1 {
            return format!("line {}: AVL {:?}, VOLAR {:?}", k + 1, pair.0, pair.1);
        }
    }
    "one text is longer".to_string()
}

#[test]
fn every_scenario_file_prints_avls_text() {
    let data = workspace_root().join("tests/data");
    let all = std::fs::read(data.join("startup/load-text.txt")).unwrap();
    let (mut equal, mut refused) = (0, Vec::new());
    let mut more: BTreeMap<&str, usize> = BTreeMap::new();
    let records = records(&all);
    for (path, avl) in &records {
        let path_on_disk = data.join(path);
        let bytes = std::fs::read(&path_on_disk).unwrap();
        let name = path_on_disk.file_name().unwrap().to_str().unwrap();
        let Ok((file, text)) = load_avl_text(&bytes, path_on_disk.parent().unwrap(), name) else {
            refused.push(path.as_str());
            continue;
        };
        // The same file as `load_avl_bytes`.
        let plain =
            volar_geom::input::load_avl_bytes(&bytes, path_on_disk.parent().unwrap()).unwrap();
        assert_eq!(format!("{plain:?}"), format!("{file:?}"), "{path}");
        match text.more {
            None => {
                assert!(
                    *avl == text.bytes,
                    "{path}: {}",
                    first_difference(avl, &text.bytes)
                );
                equal += 1;
            }
            Some(w) => {
                let kind = [
                    "LEFIND",
                    "SINVRT",
                    "MAKESURF",
                    "MAKEBODY",
                    "READBL",
                    "AINPUT",
                    "keeps body",
                    "can't be trusted",
                    "past its arrays",
                    "inside '",
                ]
                .into_iter()
                .find(|k| w.message.contains(k))
                .unwrap_or_else(|| panic!("{path}: {}", w.message));
                *more.entry(kind).or_default() += 1;
                // Not a guess: AVL's text is another one, unless AVL only
                // wrote past its arrays.
                if !["can't be trusted", "past its arrays"].contains(&kind) {
                    assert!(*avl != text.bytes, "{path}: {}", w.message);
                }
            }
        }
    }
    assert_eq!(records.len(), 402);
    assert_eq!(
        refused,
        [
            "avl-quirks/nspan-negative/g02_first_m5.avl",
            "avl-quirks/nspan-negative/g04_middle_m5.avl",
            "avl-quirks/nspan-negative/g06_last_interval_m5.avl",
        ]
    );
    let counted: Vec<(&str, usize)> = more.into_iter().collect();
    assert_eq!(
        (equal, counted),
        (
            349,
            vec![
                ("LEFIND", 11),
                ("MAKEBODY", 6),
                ("MAKESURF", 9),
                ("SINVRT", 5),
                ("can't be trusted", 12),
                ("inside '", 1),
                ("keeps body", 4),
                ("past its arrays", 2),
            ]
        )
    );
}

#[test]
fn every_samples_log_holds_its_text() {
    let mut n = 0;
    for entry in std::fs::read_dir(workspace_root().join("reference/outputs")).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(log) = std::fs::read(folder.join("avl.log")) else {
            continue;
        };
        let sample = folder.file_name().unwrap().to_str().unwrap().to_string();
        let name = format!("{sample}.avl");
        let bytes = std::fs::read(runs_dir().join(&name)).unwrap();
        let (_, text) = load_avl_text(&bytes, &runs_dir(), &name).unwrap();
        assert_eq!(text.more, None, "{sample}");
        let at = log
            .windows(16)
            .position(|w| w == b"\n Reading file: ")
            .unwrap();
        let rest = &log[at..];
        assert!(
            rest.starts_with(&text.bytes),
            "{sample}: {}",
            first_difference(rest, &text.bytes)
        );
        // Nothing of INPUT's is left out: the mass file's rule is next.
        assert!(
            rest[text.bytes.len()..].starts_with(b"\n ------------------------------"),
            "{sample}"
        );
        n += 1;
    }
    assert_eq!(n, 55);
}
