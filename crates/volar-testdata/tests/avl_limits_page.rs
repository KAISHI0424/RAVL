//! T258: `docs/avl-limits.md` lists every limit VOLAR checks. Every numeric
//! `pub const` in `volar_geom::input` and `volar_io::avl` (the limit
//! constants) has a row naming it, with its value; every constant a row
//! names exists in the source with that value; and every scenario folder a
//! row names exists in `tests/data/avl-quirks/` with its AVL log.

use std::collections::BTreeMap;

use volar_testdata::workspace_root;

/// `crate::module::NAME` -> value, for the numeric constants of a source
/// file (`pub const NAME: usize|i32 = value;`).
fn constants(path: &str, module: &str, out: &mut BTreeMap<String, String>) {
    let src = std::fs::read_to_string(workspace_root().join(path)).unwrap();
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("pub const ") else {
            continue;
        };
        let (name, rest) = rest.split_once(':').unwrap();
        let (ty, value) = rest.split_once('=').unwrap();
        if ["usize", "i32"].contains(&ty.trim()) {
            let value = value.trim().trim_end_matches(';').to_string();
            out.insert(format!("{module}::{name}"), value);
        }
    }
}

/// The text between the first pair of backticks in each `|` cell.
fn ticked(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

#[test]
fn limits_page_lists_every_limit() {
    let page = std::fs::read_to_string(workspace_root().join("docs/avl-limits.md")).unwrap();
    let mut source = BTreeMap::new();
    constants(
        "crates/volar-geom/src/input.rs",
        "volar_geom::input",
        &mut source,
    );
    let avl = workspace_root().join("crates/volar-io/src/avl");
    let mut files: Vec<_> = std::fs::read_dir(&avl)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    for f in &files {
        constants(
            &format!("crates/volar-io/src/avl/{f}"),
            "volar_io::avl",
            &mut source,
        );
    }
    // Other limits the page lists: their own modules.
    let mut extra = BTreeMap::new();
    constants(
        "crates/volar-io/src/coords.rs",
        "volar_io::coords",
        &mut extra,
    );
    constants(
        "crates/volar-io/src/lexer.rs",
        "volar_io::lexer",
        &mut extra,
    );
    constants(
        "crates/volar-io/src/userio.rs",
        "volar_io::userio",
        &mut extra,
    );

    let mut listed = BTreeMap::new();
    let mut folders = Vec::new();
    for row in page
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Limit"))
    {
        let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
        let names = ticked(cells[1]);
        assert_eq!(names.len(), 1, "{row}");
        let value: String = cells[2].chars().take_while(char::is_ascii_digit).collect();
        assert!(
            listed.insert(names[0].to_string(), value).is_none(),
            "{row}"
        );
        for t in ticked(cells.last().unwrap()) {
            if let Some(folder) = t.strip_suffix('/') {
                folders.push(folder.to_string());
            }
        }
    }
    // Every limit constant of the two modules is on the page, with its value.
    assert_eq!(source.len(), 15, "{source:?}");
    for (name, value) in &source {
        assert_eq!(
            listed.get(name),
            Some(value),
            "{name} on docs/avl-limits.md"
        );
    }
    // Every constant the page names exists, with the value given.
    for (name, value) in &listed {
        let actual = source.get(name).or_else(|| extra.get(name));
        assert_eq!(actual, Some(value), "{name}");
    }
    assert_eq!(listed.len(), 18);
    // Every scenario folder named exists and has AVL's log.
    folders.sort();
    folders.dedup();
    assert_eq!(folders.len(), 15, "{folders:?}");
    let q = workspace_root().join("tests/data/avl-quirks");
    for f in &folders {
        assert!(q.join(f).is_dir(), "{f}/");
        assert!(q.join(format!("{f}.txt")).is_file(), "{f}.txt");
    }
}
