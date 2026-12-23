//! T638: `docs/stl-export.md` describes `volar stl`.
//!
//! - Every option the page names is in `volar stl --help`, and every option
//!   of the help (but `--help` and `--version`) is on the page, in the
//!   options table with the help's default.
//! - The tolerances and the binary header prefix it quotes are the
//!   library's.
//! - Its example commands run (in a copy of the sample folder) and write
//!   their files.

use std::collections::BTreeSet;
use std::path::Path;

use assert_cmd::Command;
use volar_testdata::{runs_dir, workspace_root};

fn page() -> String {
    std::fs::read_to_string(workspace_root().join("docs/stl-export.md"))
        .unwrap()
        .replace("\r\n", "\n")
}

fn help() -> String {
    let out = Command::cargo_bin("volar")
        .unwrap()
        .args(["stl", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

/// Every `--long-option` in `text`.
fn long_options(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i + 2 < b.len() {
        let starts = b[i] == b'-'
            && b[i + 1] == b'-'
            && b[i + 2].is_ascii_lowercase()
            && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'-'));
        if starts {
            let mut j = i + 2;
            while j < b.len() && (b[j].is_ascii_lowercase() || b[j] == b'-') {
                j += 1;
            }
            found.insert(text[i..j].to_string());
            i = j;
        } else {
            i += 1;
        }
    }
    found
}

#[test]
fn options_match_the_help() {
    let page = page();
    let help = help();
    let on_page = long_options(&page);
    let mut in_help = long_options(&help);
    for o in &on_page {
        assert!(
            in_help.contains(o),
            "{o} is on the page but not in the help"
        );
    }
    in_help.remove("--help");
    in_help.remove("--version");
    assert_eq!(
        in_help.iter().cloned().collect::<Vec<_>>(),
        [
            "--ascii",
            "--body-points",
            "--chord-points",
            "--flat-thickness",
            "--format",
            "--info",
            "--output",
            "--quiet",
            "--scale",
            "--sharp-te",
            "--skip"
        ]
    );
    // Each one has a row in the options table.
    let rows: Vec<&str> = page.lines().filter(|l| l.starts_with("| `-")).collect();
    for o in &in_help {
        assert_eq!(
            rows.iter().filter(|r| r.contains(&format!("`{o}"))).count(),
            1,
            "{o} has no row of its own"
        );
    }
    assert_eq!(rows.len(), in_help.len());
    // The short option and the body points' default agree with the help.
    assert!(help.contains("-o, --output <OUT>"));
    assert!(page.contains("| `-o`, `--output OUT` |"));
    assert!(help.contains("[default: stl] [possible values: stl, obj, vtk]"));
    assert!(page.contains("| `--format stl`, `obj` or `vtk` | `stl` |"));
    assert!(help.contains("Points around each body ring [default: 24]"));
    assert!(page.contains("| `--body-points N` | 24 |"));
    assert!(help.contains("--chord-points <N>"));
    assert!(help.contains("--sharp-te <FRACTION>"));
    assert!(help.contains("--scale <K|m>"));
}

#[test]
fn quoted_constants_are_the_librarys() {
    let page = page();
    assert_eq!(volar_geom::loft::EDGE_TOLERANCE, 1e-12);
    assert_eq!(volar_geom::body_mesh::END_POINT_TOLERANCE, 1e-12);
    assert!(page.contains("within 1e-12 of its chord"));
    assert!(page.contains("at most 1e-12 of the body's\nlength"));
    assert!(page.contains(&format!("`{}`", volar_io::stl::BINARY_HEADER_PREFIX)));
    assert_eq!(volar_geom::solids::stl_name("Wing (YDUP)"), "Wing_YDUP");
    assert!(page.contains("(`Wing (YDUP)` becomes `Wing_YDUP`)"));
    assert_eq!(
        volar_geom::solids::unique_stl_names(["a", "a", "a"]),
        ["a", "a_2", "a_3"]
    );
    for (unit, _) in [
        ("m", 1.0),
        ("cm", 0.01),
        ("mm", 0.001),
        ("ft", 0.3048),
        ("in", 0.0254),
    ] {
        assert!(
            volar_geom::solids::metres_per_unit(unit).is_some(),
            "{unit}"
        );
    }
    assert!(page.contains("units `m`, `cm`, `mm`, `ft`, `in`"));
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_file() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn examples_run() {
    let page = page();
    // The commands of the first ```sh block, without their comments.
    let block = page.split("```sh\n").nth(1).unwrap();
    let block = &block[..block.find("```").unwrap()];
    let commands: Vec<&str> = block
        .lines()
        .map(|l| l.split('#').next().unwrap().trim())
        .filter(|l| !l.is_empty())
        .collect();
    assert_eq!(commands.len(), 4);
    let dir = std::env::temp_dir().join(format!("volar-stlpage-{}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&runs_dir(), &dir);
    for c in commands {
        let words: Vec<&str> = c.split_whitespace().collect();
        assert_eq!(&words[..2], ["volar", "stl"], "{c}");
        let out_file = match words.iter().position(|w| *w == "-o") {
            Some(i) => words[i + 1].to_string(),
            None => {
                let ext = words
                    .iter()
                    .position(|w| *w == "--format")
                    .map_or("stl", |i| words[i + 1]);
                words[2].replace(".avl", &format!(".{ext}"))
            }
        };
        let _ = std::fs::remove_file(dir.join(&out_file));
        let out = Command::cargo_bin("volar")
            .unwrap()
            .current_dir(&dir)
            .args(&words[1..])
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(out.status.success(), "{c}: {err}");
        assert!(out.stdout.is_empty(), "{c}");
        assert!(dir.join(&out_file).is_file(), "{c}");
        assert!(
            err.contains(&format!("volar stl: wrote {out_file}: ")),
            "{c}: {err}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
