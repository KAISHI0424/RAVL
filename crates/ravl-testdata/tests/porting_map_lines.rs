//! T1871: every row of docs/porting-map.md names a routine that its
//! Fortran file (found under reference/avl-3.52 by the section's file
//! name) declares on the row's line: `SUBROUTINE NAME`, `FUNCTION NAME`
//! (with or without a type), `ENTRY NAME` or `PROGRAM NAME`. A wrong line or a renamed
//! routine fails; BDUPL's line was 890 for 894 before this test.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ravl_testdata::workspace_root;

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
    assert_eq!(checked, 219);
}

#[test]
fn declares_reads_fortran_headers() {
    assert!(declares("      SUBROUTINE BDUPL(NN,YDUPL,MSG)", "BDUPL"));
    assert!(declares("      REAL FUNCTION DOT(A,B)", "dot"));
    assert!(declares("      ENTRY RUNINI2", "RUNINI2"));
    assert!(!declares("        CALL BDUPL(NN,YDUPL,MSG)", "BDUPL"));
    assert!(!declares("      SUBROUTINE BDUPLX(NN)", "BDUPL"));
}
