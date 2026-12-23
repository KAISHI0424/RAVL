//! T1000: `docs/sweeps.md` names every public item of `volar_aero::sweep`
//! and only test files that exist. (Its code block runs as a doc test
//! through `volar_aero::SweepsDoc`.)

use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn the_page_names_every_public_item() {
    let page = read("docs/sweeps.md");
    let src = read("crates/volar-aero/src/sweep.rs");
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
        let full = format!("volar_aero::sweep::{item}");
        assert!(
            quoted.iter().any(|q| *q == item || *q == full),
            "docs/sweeps.md does not name `{item}`"
        );
    }
    let mut files = 0;
    for q in quoted.iter().filter(|q| q.ends_with(".rs")) {
        let path = workspace_root().join("crates/volar-aero/tests").join(q);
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

/// The rows (cells, the sample first) of the table whose header starts
/// with `start`, after its separator line.
fn rows(page: &str, start: &str) -> Vec<Vec<String>> {
    let mut lines = page.lines().skip_while(|l| !l.starts_with(start)).skip(2);
    let mut out = Vec::new();
    for l in lines.by_ref() {
        if !l.starts_with('|') {
            break;
        }
        out.push(
            l.trim_matches('|')
                .split('|')
                .map(|c| c.trim().to_string())
                .collect(),
        );
    }
    out
}

/// T1567: every row of the fast-path tables has a cell per column, every
/// Linux gap is at most its bound, and every musl gap at most the
/// off-glibc allowance (ten times the bound, at least 1e-15, T1330);
/// `none` pairs with `none`. The first error found, or `Ok`.
fn check_fast_path_rows(page: &str) -> Result<(), String> {
    let bounds_h = header(page, "| Sample | Bound |").ok_or("no bounds table")?;
    let gaps_h = header(page, "| Sample | Gap |").ok_or("no musl gap table")?;
    let bounds = rows(page, "| Sample | Bound |");
    let gaps = rows(page, "| Sample | Gap |");
    let num = |s: &str| -> Result<Option<f64>, String> {
        if s == "none" {
            Ok(None)
        } else {
            s.parse()
                .map(Some)
                .map_err(|_| format!("`{s}` is not a number"))
        }
    };
    // `musl`: the off-glibc allowance instead of the bound itself.
    let within = |what: &str, gap: &str, bound: Option<f64>, musl: bool| -> Result<(), String> {
        match (num(gap)?, bound) {
            (None, None) => Ok(()),
            (Some(g), Some(b)) => {
                let limit = if musl { (10.0 * b).max(1e-15) } else { b };
                if g > limit {
                    Err(format!("{what}: {g:e} above {limit:.1e}"))
                } else {
                    Ok(())
                }
            }
            _ => Err(format!("{what}: `none` against a number")),
        }
    };
    let mut bound_of = std::collections::BTreeMap::new();
    for r in &bounds {
        if r.len() != bounds_h.len() {
            return Err(format!(
                "{}: {} cells, not {}",
                r[0],
                r.len(),
                bounds_h.len()
            ));
        }
        for k in (1..r.len()).step_by(2) {
            let b = num(&r[k])?;
            within(
                &format!("{} {}", r[0], bounds_h[k + 1]),
                &r[k + 1],
                b,
                false,
            )?;
            let kind = bounds_h[k]
                .trim_start_matches("Bound")
                .trim_start_matches(", ");
            bound_of.insert((r[0].clone(), kind.to_string()), b);
        }
    }
    for r in &gaps {
        if r.len() != gaps_h.len() {
            return Err(format!(
                "{} (musl): {} cells, not {}",
                r[0],
                r.len(),
                gaps_h.len()
            ));
        }
        for (k, g) in r.iter().enumerate().skip(1) {
            let kind = gaps_h[k].trim_start_matches("Gap").trim_start();
            let b = bound_of
                .get(&(r[0].clone(), kind.to_string()))
                .ok_or_else(|| format!("{} (musl): no bound row", r[0]))?;
            within(&format!("{} (musl) {}", r[0], gaps_h[k]), g, *b, true)?;
        }
    }
    if bounds.len() < 40 || gaps.is_empty() {
        return Err(format!(
            "{} bound rows, {} musl rows",
            bounds.len(),
            gaps.len()
        ));
    }
    Ok(())
}

#[test]
fn fast_path_table_rows_hold() {
    let page = read("docs/sweeps.md");
    assert_eq!(check_fast_path_rows(&page), Ok(()));
    let bad = |from: &str, to: &str| {
        assert!(page.contains(from), "{from}");
        check_fast_path_rows(&page.replacen(from, to, 1)).unwrap_err()
    };
    // A Linux gap above its bound, a short row, a musl gap past the
    // allowance, `none` against a number.
    assert_eq!(
        bad("| gap | 1e-15 | 4.4e-17 |", "| gap | 1e-15 | 4.4e-15 |"),
        "gap Largest gap on Linux: 4.4e-15 above 1.0e-15"
    );
    assert_eq!(
        bad("| gap | 1e-15 | 4.4e-17 |", "| gap | 1e-15 |"),
        "gap: 14 cells, not 15"
    );
    assert_eq!(
        bad("| gap | 3.5e-17 |", "| gap | 3.5e-13 |"),
        "gap (musl) Gap: 3.5e-13 above 1.0e-14"
    );
    assert_eq!(
        bad(
            "| gap | 3.5e-17 | 3.5e-17 | 8.3e-17 | 8.3e-17 | 3.5e-17 | 2.3e-16 | none |",
            "| gap | 3.5e-17 | 3.5e-17 | 8.3e-17 | 8.3e-17 | 3.5e-17 | 2.3e-16 | 1e-17 |"
        ),
        "gap (musl) Gap hinges: `none` against a number"
    );
}
