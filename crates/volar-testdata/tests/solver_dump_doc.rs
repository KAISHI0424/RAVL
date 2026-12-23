//! T834: `docs/solver-dump.md` describes every row kind of `solver.txt`:
//! its table lists exactly the parser's keys, in the order the rows come.

use volar_testdata::{solver_keys, workspace_root};

/// The keys of the doc's table rows (`` | `KEY` | ... ``), in order.
fn documented(doc: &str) -> Vec<String> {
    doc.lines()
        .filter_map(|l| l.strip_prefix("| `"))
        .filter_map(|l| l.split_once("` |").map(|(k, _)| k.to_string()))
        .collect()
}

fn doc() -> String {
    std::fs::read_to_string(workspace_root().join("docs/solver-dump.md"))
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn every_key_is_described_in_order() {
    let keys: Vec<String> = solver_keys().iter().map(|k| (*k).to_string()).collect();
    assert_eq!(documented(&doc()), keys);
    assert_eq!(keys.len(), 71);
}

#[test]
fn a_missing_or_extra_row_shows() {
    let doc = doc();
    let keys: Vec<String> = solver_keys().iter().map(|k| (*k).to_string()).collect();
    let without: String = doc
        .lines()
        .filter(|l| !l.starts_with("| `S2CDV` |"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(documented(&without), keys);
    let extra = doc + "| `S5TOT` | made up | 4 | T999 |\n";
    assert_ne!(documented(&extra), keys);
}
