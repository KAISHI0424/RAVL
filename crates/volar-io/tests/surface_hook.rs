//! T223: `parse_avl_in_checking` runs its check on each surface when AVL
//! builds it: once per surface, in file order, when the next `SURFACE`,
//! `BODY`, `EOF` or the end of the file closes it, after the parser's own
//! checks; its error stops the parse there.

use std::cell::RefCell;

use volar_io::avl::parse_avl_in_checking;
use volar_io::lexer::LexError;

const HEAD: &str = "T\n0\n0 0 0\n1 1 1\n0 0 0\n";
const SECS: &str = "SECTION\n0 0 0 1 0\nSECTION\n0 1 0 1 0\n";

fn run(src: &str, fail_on: &str) -> (Result<usize, LexError>, Vec<String>) {
    let seen = RefCell::new(Vec::new());
    let r = parse_avl_in_checking(src, std::path::Path::new("."), |s| {
        seen.borrow_mut().push(format!("{}@{}", s.name, s.line));
        if s.name == fail_on {
            Err(LexError {
                line: s.line,
                column: 1,
                message: format!("stop at {}", s.name),
            })
        } else {
            Ok(())
        }
    });
    (r.map(|f| f.surfaces.len()), seen.into_inner())
}

#[test]
fn once_per_surface_in_order() {
    let src = format!(
        "{HEAD}SURFACE\nA\n4 1\n{SECS}BODY\nB\n4 1\nSURFACE\nC\n4 1\n{SECS}\
         SURFACE\nD\n4 1\n{SECS}EOF\nSURFACE\nE\nxyz\n"
    );
    let (r, seen) = run(&src, "");
    assert_eq!(r, Ok(3));
    assert_eq!(seen, ["A@8", "C@18", "D@25"]);
}

#[test]
fn its_error_comes_before_later_ones() {
    let src = format!("{HEAD}SURFACE\nA\n4 1\n{SECS}SURFACE\nB\nxyz\n");
    let (r, seen) = run(&src, "A");
    assert_eq!(r.unwrap_err().message, "stop at A");
    assert_eq!(seen, ["A@8"]);
    // Without it, the bad line is the error.
    let (r, _) = run(&src, "");
    assert_eq!(r.unwrap_err().line, 15);
}

#[test]
fn after_the_parsers_own_checks() {
    // One section: the parser stops first and the hook never runs.
    let src = format!("{HEAD}SURFACE\nA\n4 1\nSECTION\n0 0 0 1 0\n");
    let (r, seen) = run(&src, "A");
    assert!(r.unwrap_err().message.contains("at least 2"));
    assert!(seen.is_empty());
    // No surfaces: never called.
    let (r, seen) = run(&format!("{HEAD}BODY\nB\n4 1\n"), "A");
    assert_eq!(r, Ok(0));
    assert!(seen.is_empty());
}

/// T247: each surface knows the line of the keyword that closed it (where
/// AVL builds it), both in the check and in the parsed file: a `SURFACE` or
/// `BODY` keyword gives its line, an `EOF` line or the end of the file none.
/// Comment and blank lines before the keyword don't move it.
#[test]
fn closing_keyword_line() {
    let src = format!(
        "{HEAD}SURFACE\nA\n4 1\n{SECS}# note\n\nBODY\nB\n4 1\nSURFACE\nC\n4 1\n{SECS}\
         SURFACE\nD\n4 1\n{SECS}EOF\nSURFACE\nE\nxyz\n"
    );
    let seen = RefCell::new(Vec::new());
    let f = parse_avl_in_checking(&src, std::path::Path::new("."), |s| {
        seen.borrow_mut().push((s.name.clone(), s.closed_at));
        Ok(())
    })
    .unwrap();
    let want = [
        ("A".to_string(), Some(15)),
        ("C".to_string(), Some(25)),
        ("D".to_string(), None),
    ];
    assert_eq!(seen.into_inner(), want);
    let got: Vec<_> = f
        .surfaces
        .iter()
        .map(|s| (s.name.clone(), s.closed_at))
        .collect();
    assert_eq!(got, want);
    let src = format!("{HEAD}SURFACE\nA\n4 1\n{SECS}\n\n");
    let f = parse_avl_in_checking(&src, std::path::Path::new("."), |_| Ok(())).unwrap();
    assert_eq!(f.surfaces[0].closed_at, None);
}
