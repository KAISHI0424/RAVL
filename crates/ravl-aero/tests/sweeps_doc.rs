//! T1000: `docs/sweeps.md` names every public item of `ravl_aero::sweep`
//! and only test files that exist. (Its code block runs as a doc test
//! through `ravl_aero::SweepsDoc`.)

use ravl_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn the_page_names_every_public_item() {
    let page = read("docs/sweeps.md");
    let src = read("crates/ravl-aero/src/sweep.rs");
    let quoted: Vec<&str> = page.split('`').skip(1).step_by(2).collect();
    let mut items = Vec::new();
    for l in src.lines() {
        for k in ["fn", "struct", "enum", "const"] {
            if let Some(rest) = l.strip_prefix(&format!("pub {k} ")) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                items.push(name);
            }
        }
    }
    assert!(items.len() >= 10, "{items:?}");
    for item in &items {
        let full = format!("ravl_aero::sweep::{item}");
        assert!(
            quoted.iter().any(|q| *q == item || *q == full),
            "docs/sweeps.md does not name `{item}`"
        );
    }
    let mut files = 0;
    for q in quoted.iter().filter(|q| q.ends_with(".rs")) {
        let path = workspace_root().join("crates/ravl-aero/tests").join(q);
        assert!(
            path.is_file(),
            "docs/sweeps.md names {q}, which is not a test file"
        );
        files += 1;
    }
    assert!(files >= 4, "{files}");
}

/// The header cells of the first table whose header starts with `start`.
fn header(page: &str, start: &str) -> Option<Vec<String>> {
    page.lines().find(|l| l.starts_with(start)).map(|l| {
        l.trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect()
    })
}

/// T1502: the fast-path tables' headers. In the bounds table every
/// `Bound[, X]` column is followed by its `Largest gap` column (`Largest
/// gap on Linux` for the plain bound, `Largest gap X` for the others),
/// and every `Gap[ X]` column of the musl table names a `Bound[, X]`
/// column of the bounds table. The first error found, or `Ok`.
fn check_fast_path_tables(page: &str) -> Result<(), String> {
    let bounds = header(page, "| Sample | Bound |").ok_or("no bounds table")?;
    let gaps = header(page, "| Sample | Gap |").ok_or("no musl gap table")?;
    let mut kinds = Vec::new();
    let cols = &bounds[1..];
    if cols.len() % 2 != 0 {
        return Err(format!("{} columns after Sample, not pairs", cols.len()));
    }
    for pair in cols.chunks(2) {
        let kind = match pair[0].strip_prefix("Bound") {
            Some("") => "",
            Some(rest) => rest
                .strip_prefix(", ")
                .ok_or_else(|| format!("`{}` is not `Bound, X`", pair[0]))?,
            None => return Err(format!("`{}` is not a bound column", pair[0])),
        };
        let want = if kind.is_empty() {
            "Largest gap on Linux".to_string()
        } else {
            format!("Largest gap {kind}")
        };
        if pair[1] != want {
            return Err(format!(
                "`{}` is followed by `{}`, not `{want}`",
                pair[0], pair[1]
            ));
        }
        kinds.push(kind);
    }
    for g in &gaps[1..] {
        let kind = match g.strip_prefix("Gap") {
            Some("") => "",
            Some(rest) => rest
                .strip_prefix(' ')
                .ok_or_else(|| format!("`{g}` is not `Gap X`"))?,
            None => return Err(format!("`{g}` is not a gap column")),
        };
        if !kinds.contains(&kind) {
            return Err(format!("`{g}` names no bound column"));
        }
    }
    Ok(())
}

#[test]
fn fast_path_table_headers_pair_up() {
    let page = read("docs/sweeps.md");
    assert_eq!(check_fast_path_tables(&page), Ok(()));
    // A renamed or missing column is found.
    let bad = |from: &str, to: &str| {
        assert!(page.contains(from), "{from}");
        check_fast_path_tables(&page.replacen(from, to, 1)).unwrap_err()
    };
    assert_eq!(
        bad("| Largest gap strips |", "| Largest gaps strips |"),
        "`Bound, strips` is followed by `Largest gaps strips`, not `Largest gap strips`"
    );
    assert_eq!(
        bad(" Bound, hinges | Largest gap hinges |", ""),
        "`Gap hinges` names no bound column"
    );
    assert_eq!(
        bad("| Gap strips |", "| Gap strip |"),
        "`Gap strip` names no bound column"
    );
    assert_eq!(
        bad("| Bound, surfaces |", "| Bounds, surfaces |"),
        "`Bounds, surfaces` is not `Bound, X`"
    );
    assert_eq!(
        bad("| Largest gap on Linux |", "|"),
        "13 columns after Sample, not pairs"
    );
}
