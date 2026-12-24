//! T1871: every row of docs/porting-map.md names a routine that its
//! Fortran file (found under reference/avl-3.52 by the section's file
//! name) declares on the row's line: `SUBROUTINE NAME`, `FUNCTION NAME`
//! (with or without a type), `ENTRY NAME` or `PROGRAM NAME`. A wrong line or a renamed
//! routine fails; BDUPL's line was 890 for 894 before this test.
//!
//! T1872: and the map is complete: every routine a mapped Fortran file
//! declares has a row (EISPACK aside, whose table lists only `RG` and
//! what it reaches); DGETRF2 and SGETRF2 had none.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use volar_testdata::workspace_root;

fn fortran_files(dir: &Path, out: &mut HashMap<String, PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            fortran_files(&p, out);
        } else {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if name.ends_with(".f") || name.ends_with(".F") || name.ends_with(".f90") {
                // src/ comes before the other folders in sorted order only
                // by chance; keep the first, and src wins below.
                out.entry(name).or_insert(p);
            }
        }
    }
}

/// Whether the Fortran `line` declares `routine`.
fn declares(line: &str, routine: &str) -> bool {
    let up = line.to_uppercase();
    let words: Vec<&str> = up
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    words.windows(2).any(|w| {
        matches!(w[0], "SUBROUTINE" | "FUNCTION" | "ENTRY" | "PROGRAM")
            && w[1] == routine.to_uppercase()
    })
}

#[test]
fn every_row_names_its_routine_on_its_line() {
    let root = workspace_root();
    let avl = root.join("reference/avl-3.52");
    let mut files = HashMap::new();
    fortran_files(&avl.join("src"), &mut files);
    fortran_files(&avl, &mut files);
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut file = String::new();
    let (mut checked, mut wrong) = (0, Vec::new());
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if l.starts_with("## ") {
            // A new part of the page: its tables list files, not routines,
            // until the next file heading.
            file.clear();
            continue;
        }
        if !l.starts_with("| `") || file.is_empty() {
            continue;
        }
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        // The line is the cell after the kind; the EISPACK table has no kind.
        let k = match cells.len() {
            0..=4 => continue,
            5 => 1,
            _ => 2,
        };
        let routine = cells[0].trim_matches('`');
        let Ok(line_no) = cells[k].parse::<usize>() else {
            wrong.push(format!("{file} {routine}: line `{}`", cells[k]));
            continue;
        };
        let path = files
            .get(&file)
            .unwrap_or_else(|| panic!("{file}: no such Fortran file"));
        let text = std::fs::read_to_string(path).unwrap();
        let line = text.lines().nth(line_no - 1).unwrap_or("");
        if !declares(line, routine) {
            wrong.push(format!(
                "{file} {routine}: line {line_no} is `{}`",
                line.trim()
            ));
        }
        checked += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(checked, 220);
}

#[test]
fn declares_reads_fortran_headers() {
    assert!(declares("      SUBROUTINE BDUPL(NN,YDUPL,MSG)", "BDUPL"));
    assert!(declares("      REAL FUNCTION DOT(A,B)", "dot"));
    assert!(declares("      ENTRY RUNINI2", "RUNINI2"));
    assert!(!declares("        CALL BDUPL(NN,YDUPL,MSG)", "BDUPL"));
    assert!(!declares("      SUBROUTINE BDUPLX(NN)", "BDUPL"));
}

#[test]
fn every_declared_routine_has_a_row() {
    let root = workspace_root();
    let avl = root.join("reference/avl-3.52");
    let mut files = HashMap::new();
    fortran_files(&avl.join("src"), &mut files);
    fortran_files(&avl, &mut files);
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut rows: HashMap<String, Vec<String>> = HashMap::new();
    let mut file = String::new();
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
        } else if l.starts_with("## ") {
            file.clear();
        } else if let Some(r) = l.strip_prefix("| `").filter(|_| !file.is_empty()) {
            let name = r.split('`').next().unwrap().to_uppercase();
            rows.entry(file.clone()).or_default().push(name);
        }
    }
    let mut missing = Vec::new();
    let mut names = 0;
    let mut mapped: Vec<&String> = rows.keys().collect();
    mapped.sort();
    for f in mapped {
        if f == "eispack.f" {
            continue;
        }
        let text = std::fs::read_to_string(&files[f]).unwrap();
        for (i, line) in text.lines().enumerate() {
            if line.starts_with(['c', 'C', '*', '!']) {
                continue;
            }
            let up = line.to_uppercase();
            let words: Vec<&str> = up
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .filter(|w| !w.is_empty())
                .collect();
            let Some(k) = words
                .iter()
                .position(|w| matches!(*w, "SUBROUTINE" | "FUNCTION" | "ENTRY" | "PROGRAM"))
            else {
                continue;
            };
            // A declaration: only type words or RECURSIVE before the keyword.
            if !words[..k].iter().all(|w| {
                matches!(
                    *w,
                    "RECURSIVE"
                        | "REAL"
                        | "INTEGER"
                        | "LOGICAL"
                        | "DOUBLE"
                        | "PRECISION"
                        | "COMPLEX"
                        | "CHARACTER"
                ) || w.parse::<u32>().is_ok()
            }) || k + 1 >= words.len()
            {
                continue;
            }
            names += 1;
            if !rows[f].iter().any(|r| r == words[k + 1]) {
                missing.push(format!("{f}:{}: {}", i + 1, words[k + 1]));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "routines with no row:\n{}",
        missing.join("\n")
    );
    assert!(names >= 150, "{names}");
}

/// The words of a Fortran line, upper case.
fn words(line: &str) -> Vec<String> {
    line.to_uppercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// T1873: the EISPACK table lists exactly `RG` and the routines it
/// reaches through eispack.f (CALLs and function references), as the
/// page says.
#[test]
fn the_eispack_table_is_what_rg_reaches() {
    let root = workspace_root();
    let text = std::fs::read_to_string(root.join("reference/avl-3.52/eispack/eispack.f")).unwrap();
    // Routine bodies and the declared functions.
    let mut bodies: HashMap<String, Vec<String>> = HashMap::new();
    let mut functions = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.starts_with(['c', 'C', '*', '!']) {
            continue;
        }
        let w = words(line);
        if let Some(k) = w.iter().position(|x| x == "SUBROUTINE" || x == "FUNCTION")
            && k + 1 < w.len()
            && w[..k]
                .iter()
                .all(|x| matches!(x.as_str(), "REAL" | "DOUBLE" | "PRECISION" | "INTEGER"))
        {
            current = w[k + 1].clone();
            if w[k] == "FUNCTION" {
                functions.push(current.clone());
            }
            bodies.insert(current.clone(), Vec::new());
            continue;
        }
        if !current.is_empty() {
            bodies.get_mut(&current).unwrap().push(line.to_uppercase());
        }
    }
    let calls = |name: &str| -> Vec<String> {
        let mut out = Vec::new();
        for l in &bodies[name] {
            let w = words(l);
            for (i, x) in w.iter().enumerate() {
                if x == "CALL" && i + 1 < w.len() {
                    out.push(w[i + 1].clone());
                }
            }
            for f in &functions {
                if l.contains(&format!("{f}(")) || l.contains(&format!("{f} (")) {
                    out.push(f.clone());
                }
            }
        }
        out
    };
    let mut reached = vec!["RG".to_string()];
    let mut i = 0;
    while i < reached.len() {
        for c in calls(&reached[i].clone()) {
            if bodies.contains_key(&c) && !reached.contains(&c) {
                reached.push(c);
            }
        }
        i += 1;
    }
    reached.sort();
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let table = &map[map.find("### `eispack.f`").unwrap()..];
    let mut rows: Vec<String> = table
        .lines()
        .filter_map(|l| l.strip_prefix("| `"))
        .map(|r| r.split('`').next().unwrap().to_string())
        .collect();
    rows.sort();
    assert_eq!(rows, reached);
    assert_eq!(rows.len(), 8);
}

/// Every `.rs` file below `dir` (no `target`).
fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries {
        let p = e.unwrap().path();
        if p.is_dir() {
            if !p.ends_with("target") {
                rs_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Whether `text` holds `word` as a whole identifier.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

/// T1874: every `ported` or `partial` row names a Rust item that some test
/// names (a file under crates/*/tests, or a `#[cfg(test)]` module); TRISOL
/// (T1875), ASKR (T1876) and GETFILE (T1877) got their own unit tests.
/// RCOPY's `copy_case` had no test before this one (run_copy_case.rs).
#[test]
fn every_port_is_named_by_a_test() {
    let root = workspace_root();
    let mut files = Vec::new();
    rs_files(&root.join("crates"), &mut files);
    let mut tests = String::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        if f.components().any(|c| c.as_os_str() == "tests") {
            tests.push_str(&text);
        } else if let Some(k) = text.find("#[cfg(test)]") {
            tests.push_str(&text[k..]);
        }
    }
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut file = String::new();
    let (mut rows, mut untested) = (0, Vec::new());
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if l.starts_with("## ") {
            file.clear();
            continue;
        }
        if !l.starts_with("| `") || file.is_empty() {
            continue;
        }
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let k = if cells.len() == 5 { 1 } else { 2 };
        if !matches!(cells[k + 2], "ported" | "partial") {
            continue;
        }
        let items: Vec<&str> = cells[k + 1]
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|s| {
                !s.is_empty()
                    && s.chars()
                        .all(|c| c.is_alphanumeric() || c == '_' || c == ':')
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        rows += 1;
        if !items
            .iter()
            .any(|i| has_word(&tests, i.rsplit("::").next().unwrap()))
        {
            untested.push(format!("{file} {}", cells[0].trim_matches('`')));
        }
    }
    untested.sort();
    assert!(untested.is_empty(), "ports no test names: {untested:?}");
    assert!(rows >= 100, "{rows}");
}

/// T1878: `replace` rows (outside T1874) name Rust items of workspace
/// crates that the crate's source mentions (10 items since T1882 marked
/// the EISPACK eigenvector routines), and every `skip` row of a
/// built file gives its reason in the notes (the files not built into AVL
/// share the one reason above their table).
#[test]
fn replace_items_exist_and_skips_give_reasons() {
    let root = workspace_root();
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut file = String::new();
    let (mut items, mut skips, mut wrong) = (0, 0, Vec::new());
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if l.starts_with("## ") {
            file.clear();
            continue;
        }
        if !l.starts_with("| `") {
            continue;
        }
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let Some(s) = cells.iter().position(|c| matches!(*c, "replace" | "skip")) else {
            continue;
        };
        let notes = cells[s + 1..].join(" | ");
        // The page's second part (files not built into AVL) gives its one
        // reason above its table.
        if file.is_empty() {
            continue;
        }
        if cells[s] == "skip" {
            skips += 1;
            if notes.trim().len() < 5 {
                wrong.push(format!("{file} {}: skip without a reason", cells[0]));
            }
            continue;
        }
        for item in cells[s - 1].split('`').skip(1).step_by(2) {
            let Some((krate, rest)) = item.split_once("::") else {
                continue;
            };
            if !krate.starts_with("volar") {
                continue;
            }
            items += 1;
            let dir = root
                .join("crates")
                .join(krate.replace('_', "-"))
                .join("src");
            let mut srcs = Vec::new();
            rs_files(&dir, &mut srcs);
            let name = rest.rsplit("::").next().unwrap();
            if srcs.is_empty()
                || !srcs
                    .iter()
                    .any(|f| has_word(&std::fs::read_to_string(f).unwrap(), name))
            {
                wrong.push(format!(
                    "{file} {}: `{item}` not in {}",
                    cells[0],
                    dir.display()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(items, 10);
    assert_eq!(skips, 14);
}

/// T1879: the second part of the page (files not built into AVL): each
/// row's routine is declared on its line in that file, as
/// every_row_names_its_routine_on_its_line checks for built files.
#[test]
fn unbuilt_rows_name_their_routine_on_their_line() {
    let root = workspace_root();
    let avl = root.join("reference/avl-3.52");
    let mut files = HashMap::new();
    fortran_files(&avl.join("src"), &mut files);
    fortran_files(&avl, &mut files);
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = map.find("## AVL source files not built into AVL").unwrap();
    let end = start + map[start..].find("## EISPACK").unwrap();
    let (mut checked, mut wrong) = (0, Vec::new());
    for l in map[start..end].lines() {
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() < 6 || !cells[0].starts_with('`') {
            continue;
        }
        let (file, routine) = (cells[0].trim_matches('`'), cells[1].trim_matches('`'));
        let path = files
            .get(file)
            .unwrap_or_else(|| panic!("{file}: no such Fortran file"));
        let text = std::fs::read_to_string(path).unwrap();
        let line_no: usize = cells[3].parse().unwrap();
        let line = text.lines().nth(line_no - 1).unwrap_or("");
        if !declares(line, routine) {
            wrong.push(format!(
                "{file} {routine}: line {line_no} is `{}`",
                line.trim()
            ));
        }
        checked += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(checked, 50);
}

/// T1880: the second part of the page is complete too: every routine the
/// unbuilt files declare has a row, and every Fortran file of
/// reference/avl-3.52/src is on the page (a built file's heading or an
/// unbuilt file's rows).
#[test]
fn unbuilt_files_are_complete_and_every_src_file_is_listed() {
    let root = workspace_root();
    let avl = root.join("reference/avl-3.52");
    let mut files = HashMap::new();
    fortran_files(&avl.join("src"), &mut files);
    fortran_files(&avl, &mut files);
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let start = map.find("## AVL source files not built into AVL").unwrap();
    let end = start + map[start..].find("## EISPACK").unwrap();
    let mut rows: HashMap<String, Vec<String>> = HashMap::new();
    for l in map[start..end].lines() {
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() >= 6 && cells[0].starts_with('`') {
            rows.entry(cells[0].trim_matches('`').to_string())
                .or_default()
                .push(cells[1].trim_matches('`').to_uppercase());
        }
    }
    let mut missing = Vec::new();
    let mut declared = 0;
    let mut unbuilt: Vec<&String> = rows.keys().collect();
    unbuilt.sort();
    for f in unbuilt {
        let text = std::fs::read_to_string(&files[f]).unwrap();
        for (i, line) in text.lines().enumerate() {
            if line.starts_with(['c', 'C', '*', '!']) {
                continue;
            }
            let w = words(line);
            let Some(k) = w.iter().position(|x| {
                matches!(x.as_str(), "SUBROUTINE" | "FUNCTION" | "ENTRY" | "PROGRAM")
            }) else {
                continue;
            };
            if k + 1 >= w.len()
                || !w[..k].iter().all(|x| {
                    matches!(
                        x.as_str(),
                        "RECURSIVE" | "REAL" | "INTEGER" | "LOGICAL" | "DOUBLE" | "PRECISION"
                    ) || x.parse::<u32>().is_ok()
                })
            {
                continue;
            }
            declared += 1;
            if !rows[f].contains(&w[k + 1]) {
                missing.push(format!("{f}:{}: {}", i + 1, w[k + 1]));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "routines with no row:\n{}",
        missing.join("\n")
    );
    assert_eq!(declared, 50);
    // Every Fortran file of src is on the page.
    let mut src: Vec<String> = std::fs::read_dir(avl.join("src"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        // AVL's upload also holds editor leftovers (`.#aero.f`, a lock
        // link, and `#aero.f#` autosaves): not sources.
        .filter(|n| (n.ends_with(".f") || n.ends_with(".F")) && !n.starts_with(['.', '#']))
        .collect();
    src.sort();
    let unlisted: Vec<&String> = src
        .iter()
        .filter(|n| !map.contains(&format!("### `{n}`")) && !rows.contains_key(*n))
        .collect();
    assert!(unlisted.is_empty(), "{unlisted:?}");
    assert!(src.len() >= 40, "{}", src.len());
}

/// T1881: the page's status counts and its list of `todo` routines (per
/// file, in page order) are what the rows say.
#[test]
fn the_summary_matches_the_rows() {
    let root = workspace_root();
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut file = String::new();
    let order = [
        "ported",
        "partial",
        "in progress",
        "replace",
        "skip",
        "todo",
    ];
    let mut counts = [0usize; 6];
    let mut todo: Vec<(String, Vec<String>)> = Vec::new();
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if l.starts_with("## ") {
            file.clear();
            continue;
        }
        if !l.starts_with("| `") || file.is_empty() {
            continue;
        }
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let k = if cells.len() == 5 { 1 } else { 2 };
        let status = cells[k + 2];
        let i = order
            .iter()
            .position(|s| *s == status)
            .unwrap_or_else(|| panic!("{file} {}: status `{status}`", cells[0]));
        counts[i] += 1;
        if status == "todo" {
            let routine = cells[0].trim_matches('`').to_string();
            match todo.last_mut() {
                Some((f, list)) if *f == file => list.push(routine),
                _ => todo.push((file.clone(), vec![routine])),
            }
        }
    }
    let counts_line = format!(
        "Rows by status (checked by `porting_map_lines.rs`): {}.",
        order
            .iter()
            .zip(counts)
            .map(|(s, n)| format!("{s} {n}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let left = todo
        .iter()
        .map(|(f, l)| format!("`{f}` {}", l.join(", ")))
        .collect::<Vec<_>>()
        .join("; ");
    let left = if left.is_empty() { "none" } else { &left };
    let todo_line = format!("Still `todo`: {left}.");
    assert!(
        map.contains(&format!("\n{counts_line}\n")),
        "want: {counts_line}"
    );
    assert!(
        map.contains(&format!("\n{todo_line}\n")),
        "want: {todo_line}"
    );
}

/// T1883: no routine has two rows under one file (MRFVM had a stale
/// `todo` row below its `ported` one), and every `todo` row's notes name
/// the task that would port it.
#[test]
fn rows_are_unique_and_todo_rows_name_a_task() {
    let root = workspace_root();
    let map = std::fs::read_to_string(root.join("docs/porting-map.md"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut file = String::new();
    let mut seen = std::collections::HashSet::new();
    let (mut dups, mut bare, mut todo) = (Vec::new(), Vec::new(), 0);
    for l in map.lines() {
        if let Some(h) = l.strip_prefix("### `") {
            file = h.split('`').next().unwrap().to_string();
            continue;
        }
        if l.starts_with("## ") {
            file.clear();
            continue;
        }
        if !l.starts_with("| `") || file.is_empty() {
            continue;
        }
        let cells: Vec<&str> = l
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let routine = cells[0].trim_matches('`').to_string();
        if !seen.insert((file.clone(), routine.clone())) {
            dups.push(format!("{file} {routine}"));
        }
        let k = if cells.len() == 5 { 1 } else { 2 };
        if cells[k + 2] == "todo" {
            todo += 1;
            let notes = cells[k + 3..].join(" | ");
            let names_task = notes.split(|c: char| !c.is_alphanumeric()).any(|w| {
                w.len() > 1 && w.starts_with('T') && w[1..].chars().all(|c| c.is_ascii_digit())
            });
            if !names_task {
                bare.push(format!("{file} {routine}"));
            }
        }
    }
    assert!(dups.is_empty(), "rows twice: {dups:?}");
    assert!(bare.is_empty(), "todo rows naming no task: {bare:?}");
    assert_eq!(todo, 0);
}
