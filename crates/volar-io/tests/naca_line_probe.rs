//! T176: the NACA designator line, read by VOLAR exactly as AVL reads it, on
//! every line of the probe input (`tools/probes/data/naca_lines.txt`, probe
//! `naca_line`, which runs AVL's own `READ(LINE,*,ERR=990) IDES` from
//! `ainput.f` on each line). AVL reads the whole `LINE`, inline `!` comment
//! included, so `2412!x` is a read error there and here.

use volar_io::avl::parse_avl;
use volar_io::lexer::significant_lines;
use volar_io::userio::Item;
use volar_testdata::workspace_root;

fn read(path: &str) -> String {
    std::fs::read_to_string(workspace_root().join(path))
        .unwrap()
        .replace("\r\n", "\n")
}

/// The probe's `IDES` before each `READ`: a null value leaves it there.
const STALE: i64 = -999;

/// AVL's result for one line: `Some(IDES)` or `None` for a read error.
fn probe_rows(probe: &str) -> (Vec<(usize, Option<i64>)>, usize) {
    let mut rows = Vec::new();
    let mut eof = None;
    for row in probe.lines().filter(|r| !r.starts_with('#')) {
        let (a, b) = row.split_once(' ').unwrap();
        if a == "EOF" {
            eof = Some(b.parse().unwrap());
            continue;
        }
        let value = (b != "BAD").then(|| b.parse().unwrap());
        rows.push((a.parse().unwrap(), value));
    }
    (rows, eof.expect("an EOF row"))
}

#[test]
fn matches_avl_on_every_probe_line() {
    let input = read("tools/probes/data/naca_lines.txt");
    let n_lines = input.lines().count();
    let (avl, eof) = probe_rows(&read("tests/data/probes/naca_line.txt"));
    assert_eq!(eof, n_lines, "AVL read every line");
    let lines: Vec<_> = significant_lines(&input).collect();
    assert_eq!(lines.len(), avl.len());
    assert!(avl.len() >= 200, "{} lines", avl.len());
    let (mut values, mut stale, mut bad) = (0, 0, 0);
    for (l, &(iline, ides)) in lines.iter().zip(&avl) {
        assert_eq!(l.number, iline);
        let ours = l.read(&[Item::Integer]);
        let what = format!("line {iline}: {:?}", l.full);
        match ides {
            Some(STALE) => {
                // A null value: AVL keeps IDES from before, VOLAR reports it.
                let e = ours.expect_err(&what);
                assert!(e.message.contains("empty field"), "{what}: {e}");
                stale += 1;
            }
            Some(v) => {
                assert_eq!(
                    ours.map_err(|e| e.to_string()),
                    Ok(vec![v as f64]),
                    "{what}"
                );
                values += 1;
            }
            None => {
                let e = ours.expect_err(&what);
                assert!(!e.message.contains("empty field"), "{what}: {e}");
                bad += 1;
            }
        }
    }
    assert!(
        values >= 30 && stale >= 5 && bad >= 50,
        "{values} {stale} {bad}"
    );
    // The inline-comment cases that changed with T176.
    for (text, avl_ok) in [
        ("2412!x", false),
        ("2412 ! comment", true),
        ("2412!", false),
    ] {
        let i = lines.iter().position(|l| l.full == text).unwrap();
        assert_eq!(avl[i].1.is_some(), avl_ok, "{text}");
    }
}

#[test]
fn a_comment_touching_a_value_is_a_read_error_on_every_read_line() {
    // VOLAR used to cut the comment first; AVL's READ(LINE,*) sees it.
    let ok = "Test\n0.0\n0 0 0\n1 1 1\n0 0 0\n";
    assert!(parse_avl(ok).is_ok());
    let e = parse_avl("Test\n0.0!mach\n0 0 0\n1 1 1\n0 0 0\n").unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 2, column 1: expected a number, found '0.0!mach'"
    );
    // A comment where a value is still needed is read as that value.
    let e = parse_avl("Test\n0.0\n0 0 ! zsym\n1 1 1\n0 0 0\n").unwrap_err();
    assert_eq!(
        e.to_string(),
        "line 3, column 5: expected a number, found '!'"
    );
    // A comment after all the values is fine, as before.
    assert!(parse_avl("Test\n0.0 ! mach\n0 0 0 ! sym\n1 1 1\n0 0 0\n").is_ok());
}

#[test]
fn a_tab_only_designator_line_is_an_error() {
    // AVL stops with a Fortran runtime error ("End of file") on this line,
    // so the probe input leaves it out.
    let head = "Test\n0\n0 0 0\n1 1 1\n0 0 0\nSURFACE\nWing\n4 1.0\nSECTION\n0 0 0 1 0\n";
    let e = parse_avl(&format!("{head}NACA\n\t\n")).unwrap_err();
    assert_eq!(e.line, 12, "{e}");
}
