//! T141: the porting map (`docs/porting-map.md`) and the `// Ported from AVL
//! 3.52 <file>: <ROUTINE>` comments in the Rust code agree.
//!
//! - Every comment names a routine that has a row in the map, under its
//!   file, with status `ported`, `in progress`, `partial` or `replace`, and that row
//!   (Rust item or notes) names the Rust item the comment sits on.
//! - Every `ported` row names Rust items that exist: the crate's module file
//!   is there and defines the item, and the item carries a comment naming
//!   the routine.

use std::fs;
use std::path::{Path, PathBuf};

use volar_testdata::{AVL_VERSION, workspace_root};

/// A `// Ported from` comment and the item it sits on.
#[derive(Debug, Clone, PartialEq)]
struct Comment {
    path: String,
    line: usize,
    file: String,
    routine: String,
    item: String,
}

/// A row of the map.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    file: String,
    routine: String,
    rust: String,
    status: String,
    notes: String,
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            if p.file_name().unwrap() != "target" {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The name of the item declared on `line`, if it declares one.
fn item_name(line: &str) -> Option<String> {
    let mut words = line
        .trim()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .skip_while(|w| {
            matches!(
                *w,
                "pub" | "crate" | "super" | "in" | "const" | "unsafe" | "async" | "extern"
            )
        });
    match words.next()? {
        "fn" | "struct" | "enum" | "type" | "trait" | "static" | "mod" | "macro_rules" => {
            words.next().map(str::to_string)
        }
        "impl" => words
            .filter(|w| *w != "for" && w.chars().next().is_some_and(char::is_uppercase))
            .last()
            .map(str::to_string),
        // `pub const NAME: T = ...` (the `const` was skipped above).
        w if line.contains("const ")
            && w.chars()
                .all(|c| c.is_uppercase() || c == '_' || c.is_ascii_digit()) =>
        {
            Some(w.to_string())
        }
        _ => None,
    }
}

const PREFIX: &str = "// Ported from AVL ";

fn comments_in(path: &str, text: &str) -> Vec<Comment> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let Some(rest) = l.trim().strip_prefix(PREFIX) else {
            continue;
        };
        let rest = rest
            .strip_prefix(AVL_VERSION)
            .unwrap_or_else(|| panic!("{path}:{}: not AVL {AVL_VERSION}: {l}", i + 1))
            .trim();
        let (file, what) = rest
            .split_once(": ")
            .unwrap_or_else(|| panic!("{path}:{}: no '<file>: <ROUTINE>': {l}", i + 1));
        let routine: String = what
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let item = lines[i + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !(l.starts_with("//") || l.starts_with("#[") || l.is_empty()))
            .and_then(item_name)
            .unwrap_or_else(|| panic!("{path}:{}: no Rust item after the comment", i + 1));
        out.push(Comment {
            path: path.to_string(),
            line: i + 1,
            file: file.to_string(),
            routine,
            item,
        });
    }
    out
}

fn comments() -> Vec<Comment> {
    let root = workspace_root();
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    files.sort();
    files
        .iter()
        .flat_map(|p| {
            let rel = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            comments_in(&rel, &fs::read_to_string(p).unwrap())
        })
        .collect()
}

fn rows_in(map: &str) -> Vec<Row> {
    let mut file = String::new();
    let mut rows = Vec::new();
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if !l.starts_with("| `") {
            continue;
        }
        // Cells between the outer pipes (a pipe inside a cell would split it,
        // so the notes are everything after the status).
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        // Most tables have a Kind column; the EISPACK table does not.
        let k = match cells.len() {
            0..=4 => continue,
            5 => 1,
            _ => 2,
        };
        rows.push(Row {
            file: file.clone(),
            routine: cells[0].trim_matches('`').to_string(),
            rust: cells[k + 1].to_string(),
            status: cells[k + 2].to_string(),
            notes: cells[k + 3..].join(" | "),
        });
    }
    rows
}

fn rows() -> Vec<Row> {
    let map = fs::read_to_string(workspace_root().join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    rows_in(&map)
}

/// Whether `text` names `item` as a whole word.
fn names(text: &str, item: &str) -> bool {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| w == item)
}

/// Problems with the comments, given the map.
fn comment_problems(comments: &[Comment], rows: &[Row]) -> Vec<String> {
    let mut problems = Vec::new();
    for c in comments {
        let at = format!("{}:{}", c.path, c.line);
        let Some(r) = rows
            .iter()
            .find(|r| r.file == c.file && r.routine == c.routine)
        else {
            problems.push(format!(
                "{at}: {} ({}) has no row in the porting map",
                c.routine, c.file
            ));
            continue;
        };
        if !matches!(
            r.status.as_str(),
            "ported" | "in progress" | "partial" | "replace"
        ) {
            problems.push(format!(
                "{at}: {} is marked '{}' in the porting map, but `{}` ports it",
                c.routine, r.status, c.item
            ));
        } else if !names(&r.rust, &c.item) && !names(&r.notes, &c.item) {
            problems.push(format!(
                "{at}: the porting-map row for {} does not name `{}`",
                c.routine, c.item
            ));
        }
    }
    problems
}

/// Problems with the `ported` rows, given the comments and a lookup of
/// crate source text by path.
fn row_problems(
    rows: &[Row],
    comments: &[Comment],
    source: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut problems = Vec::new();
    for r in rows.iter().filter(|r| r.status == "ported") {
        let paths: Vec<&str> = r
            .rust
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|p| p.starts_with("volar_"))
            .collect();
        if paths.is_empty() {
            problems.push(format!(
                "{}: ported, but the row names no `volar_...` item",
                r.routine
            ));
        }
        for p in paths {
            let segs: Vec<&str> = p.split("::").collect();
            let krate = segs[0].replace('_', "-");
            let item = *segs.last().unwrap();
            // The module file: src/a/b.rs or src/a/b/mod.rs (or lib.rs for a
            // crate-level item); types in the path (Line::getflt) stop it.
            let modules: Vec<&str> = segs[1..segs.len() - 1]
                .iter()
                .copied()
                .take_while(|s| s.chars().next().is_some_and(char::is_lowercase))
                .collect();
            let base = format!("crates/{krate}/src");
            let candidates = if modules.is_empty() {
                vec![format!("{base}/lib.rs")]
            } else {
                let m = modules.join("/");
                vec![format!("{base}/{m}.rs"), format!("{base}/{m}/mod.rs")]
            };
            let Some((file, text)) = candidates
                .iter()
                .find_map(|f| source(f).map(|t| (f.clone(), t)))
            else {
                problems.push(format!(
                    "{}: `{p}`: no module file {}",
                    r.routine,
                    candidates.join(" or ")
                ));
                continue;
            };
            // Methods may sit in an `impl` block of a child module.
            let dir = if file.ends_with("lib.rs") {
                format!("crates/{krate}/src")
            } else {
                file.trim_end_matches(".rs")
                    .trim_end_matches("/mod")
                    .to_string()
            };
            let children: Vec<String> = text
                .lines()
                .filter_map(|l| {
                    let l = l.trim();
                    l.strip_prefix("pub mod ")
                        .or_else(|| l.strip_prefix("mod "))
                })
                .map(|m| m.trim_end_matches(';').trim())
                .filter_map(|m| {
                    source(&format!("{dir}/{m}.rs"))
                        .or_else(|| source(&format!("{dir}/{m}/mod.rs")))
                })
                .collect();
            let declared = std::iter::once(&text)
                .chain(&children)
                .any(|t| t.lines().any(|l| item_name(l).as_deref() == Some(item)));
            if !declared {
                problems.push(format!(
                    "{}: `{p}`: `{item}` is not declared in {file} or its child modules",
                    r.routine
                ));
            }
            if !comments
                .iter()
                .any(|c| c.routine == r.routine && c.item == item)
            {
                problems.push(format!(
                    "{}: `{p}` has no '// Ported from AVL {AVL_VERSION} {}: {}' comment",
                    r.routine, r.file, r.routine
                ));
            }
        }
    }
    problems
}

#[test]
fn comments_and_map_agree() {
    let comments = comments();
    let rows = rows();
    assert!(comments.len() >= 50, "{} comments", comments.len());
    assert!(rows.len() >= 260, "{} rows", rows.len());
    let root = workspace_root();
    let source = |p: &str| fs::read_to_string(root.join(p)).ok();
    let mut problems = comment_problems(&comments, &rows);
    problems.extend(row_problems(&rows, &comments, &source));
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

/// T284: the check catches a renamed, missing or demoted item in a mutated
/// copy of the real map, for every row it could happen to.
mod mutated_map {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    fn map_text() -> String {
        fs::read_to_string(workspace_root().join("docs/porting-map.md"))
            .unwrap()
            .replace("\r\n", "\n")
    }

    /// Source files by path, read once.
    fn cached_source() -> impl Fn(&str) -> Option<String> {
        let cache: Mutex<HashMap<String, Option<String>>> = Mutex::new(HashMap::new());
        let root = workspace_root();
        move |p: &str| {
            cache
                .lock()
                .unwrap()
                .entry(p.to_string())
                .or_insert_with(|| fs::read_to_string(root.join(p)).ok())
                .clone()
        }
    }

    /// The map lines that are `ported` rows, with the first `volar_...` path
    /// each names.
    fn ported_lines(map: &str) -> Vec<(usize, String)> {
        map.lines()
            .enumerate()
            .filter(|(_, l)| {
                let r = rows_in(&format!("### `x.f`: x\n{l}\n"));
                r.len() == 1 && r[0].status == "ported"
            })
            .filter_map(|(i, l)| {
                l.split('`')
                    .skip(1)
                    .step_by(2)
                    .find(|p| p.starts_with("volar_"))
                    .map(|p| (i, p.to_string()))
            })
            .collect()
    }

    fn with_line(map: &str, i: usize, new: &str) -> String {
        let mut lines: Vec<&str> = map.lines().collect();
        lines[i] = new;
        lines.join("\n")
    }

    #[test]
    fn every_renamed_item_is_caught() {
        let map = map_text();
        let comments = comments();
        let source = cached_source();
        let real = rows_in(&map);
        let ported = ported_lines(&map);
        assert!(ported.len() >= 30, "{}", ported.len());
        for (i, path) in &ported {
            let line = map.lines().nth(*i).unwrap();
            let renamed = format!("{path}_renamed_by_t284");
            let mutated = rows_in(&with_line(&map, *i, &line.replacen(path, &renamed, 1)));
            assert_eq!(mutated.len(), real.len());
            let changed: Vec<Row> = mutated
                .into_iter()
                .zip(&real)
                .filter(|(m, r)| m != *r)
                .map(|(m, _)| m)
                .collect();
            assert_eq!(changed.len(), 1, "{line}");
            let problems = row_problems(&changed, &comments, &source);
            let item = renamed.rsplit("::").next().unwrap();
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains(&format!("`{item}` is not declared"))
                        || p.contains(": no module file")),
                "{line}: {problems:?}"
            );
            assert!(
                problems.iter().any(|p| p.contains(&format!(
                    "`{renamed}` has no '// Ported from AVL {AVL_VERSION}"
                ))),
                "{line}: {problems:?}"
            );
            // The unmutated row has none.
            let original: Vec<Row> = real
                .iter()
                .filter(|r| r.routine == changed[0].routine && r.file == changed[0].file)
                .cloned()
                .collect();
            assert!(row_problems(&original, &comments, &source).is_empty());
        }
    }

    #[test]
    fn every_moved_module_is_caught() {
        let map = map_text();
        let comments = comments();
        let source = cached_source();
        for (i, path) in ported_lines(&map) {
            let line = map.lines().nth(i).unwrap();
            let moved = path.replacen("::", "::moved_by_t284::", 1);
            let rows = rows_in(&with_line(&map, i, &line.replacen(&path, &moved, 1)));
            let row: Vec<Row> = rows
                .into_iter()
                .filter(|r| r.rust.contains(&moved))
                .collect();
            assert_eq!(row.len(), 1, "{line}");
            let problems = row_problems(&row, &comments, &source);
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains(&format!("`{moved}`: no module file"))),
                "{line}: {problems:?}"
            );
        }
    }

    #[test]
    fn every_removed_or_demoted_row_is_caught() {
        let map = map_text();
        let comments = comments();
        let real = rows_in(&map);
        let mut routines: Vec<(String, String)> = comments
            .iter()
            .map(|c| (c.file.clone(), c.routine.clone()))
            .collect();
        routines.sort();
        routines.dedup();
        assert!(routines.len() >= 40, "{}", routines.len());
        for (file, routine) in &routines {
            let removed: Vec<Row> = real
                .iter()
                .filter(|r| !(r.file == *file && r.routine == *routine))
                .cloned()
                .collect();
            assert!(removed.len() < real.len(), "{file} {routine}");
            let problems = comment_problems(&comments, &removed);
            assert!(
                problems
                    .iter()
                    .any(|p| p
                        .ends_with(&format!("{routine} ({file}) has no row in the porting map"))),
                "{file} {routine}: {problems:?}"
            );
            let demoted: Vec<Row> = real
                .iter()
                .map(|r| {
                    let mut r = r.clone();
                    if r.file == *file && r.routine == *routine {
                        r.status = "todo".into();
                    }
                    r
                })
                .collect();
            let problems = comment_problems(&comments, &demoted);
            assert!(
                problems
                    .iter()
                    .any(|p| p.contains(&format!("{routine} is marked 'todo' in the porting map"))),
                "{file} {routine}: {problems:?}"
            );
        }
    }
}

#[cfg(test)]
mod gaps {
    use super::*;

    const MAP: &str = "### `aic.f`: x\n\n| Routine | Kind | Line | Rust item | Status | Notes |\n|---|---|---|---|---|---|\n\
        | `VVOR` | subroutine | 22 | `volar_aero::influence::vvor` | ported | n |\n\
        | `VSRD` | subroutine | 195 | | todo |  |\n";
    const SRC: &str =
        "/// Doc.\n// Ported from AVL 3.52 aic.f: VVOR\n#[inline]\npub fn vvor() {}\n";

    fn source(p: &str) -> Option<String> {
        (p == "crates/volar-aero/src/influence.rs").then(|| SRC.to_string())
    }

    #[test]
    fn a_consistent_pair_has_no_problems() {
        let c = comments_in("a.rs", SRC);
        assert_eq!(c[0].item, "vvor");
        assert_eq!(c[0].routine, "VVOR");
        let r = rows_in(MAP);
        assert!(comment_problems(&c, &r).is_empty());
        assert!(row_problems(&r, &c, &source).is_empty());
    }

    #[test]
    fn a_removed_row_names_the_routine() {
        let c = comments_in("a.rs", SRC);
        let r = rows_in(&MAP.replace("| `VVOR` |", "| `VVOX` |"));
        assert_eq!(
            comment_problems(&c, &r),
            ["a.rs:2: VVOR (aic.f) has no row in the porting map"]
        );
    }

    #[test]
    fn a_removed_comment_names_the_routine() {
        let src = SRC.replace("// Ported from AVL 3.52 aic.f: VVOR\n", "");
        let c = comments_in("a.rs", &src);
        let r = rows_in(MAP);
        let source = |p: &str| (p == "crates/volar-aero/src/influence.rs").then(|| src.clone());
        assert_eq!(
            row_problems(&r, &c, &source),
            [
                "VVOR: `volar_aero::influence::vvor` has no '// Ported from AVL 3.52 aic.f: VVOR' comment"
            ]
        );
    }

    #[test]
    fn a_missing_item_or_module_is_named() {
        let c = comments_in("a.rs", SRC);
        let r = rows_in(&MAP.replace("influence::vvor", "influence::vvor2"));
        let p = row_problems(&r, &c, &source);
        assert!(p.contains(&"VVOR: `volar_aero::influence::vvor2`: `vvor2` is not declared in crates/volar-aero/src/influence.rs or its child modules".to_string()), "{p:?}");
        let r = rows_in(&MAP.replace("influence::vvor", "nowhere::vvor"));
        assert_eq!(
            row_problems(&r, &c, &source),
            [
                "VVOR: `volar_aero::nowhere::vvor`: no module file crates/volar-aero/src/nowhere.rs or crates/volar-aero/src/nowhere/mod.rs"
            ]
        );
    }

    #[test]
    fn a_todo_row_or_an_unnamed_item_is_reported() {
        let c = comments_in("a.rs", SRC);
        let r = rows_in(&MAP.replace("| ported |", "| todo |"));
        assert_eq!(
            comment_problems(&c, &r),
            ["a.rs:2: VVOR is marked 'todo' in the porting map, but `vvor` ports it"]
        );
        let r = rows_in(&MAP.replace(
            "`volar_aero::influence::vvor` | ported | n",
            "`volar_aero::influence::x` | in progress | n",
        ));
        assert_eq!(
            comment_problems(&c, &r),
            ["a.rs:2: the porting-map row for VVOR does not name `vvor`"]
        );
    }

    #[test]
    fn item_names() {
        assert_eq!(
            item_name("pub fn getflt(&self) {").as_deref(),
            Some("getflt")
        );
        assert_eq!(
            item_name("pub(crate) fn header(").as_deref(),
            Some("header")
        );
        assert_eq!(
            item_name("pub const LINE_LENGTH: usize = 256;").as_deref(),
            Some("LINE_LENGTH")
        );
        assert_eq!(item_name("impl MassFile {").as_deref(), Some("MassFile"));
        assert_eq!(
            item_name("pub struct Freestream {").as_deref(),
            Some("Freestream")
        );
        assert_eq!(item_name("let x = 1;"), None);
    }
}
