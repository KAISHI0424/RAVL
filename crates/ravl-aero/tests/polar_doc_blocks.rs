//! T1853: the polar CSV example of docs/polars.md (its first ```text
//! block) is a table `read_polar_csv` reads, and the Rust example further
//! down the page (a doc test of ravl-aero) reads the same table, so the
//! page's two copies can't drift apart.

use ravl_io::polar::read_polar_csv;
use ravl_testdata::doc_blocks;

/// The text of the Rust string literal that starts at `"` in `src`:
/// `\n` escapes and `\` line continuations (which skip the next line's
/// leading blanks), as rustc reads them.
fn rust_literal(src: &str) -> String {
    let body = &src[src.find('"').unwrap() + 1..];
    let mut out = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => return out,
            '\\' => match chars.next().unwrap() {
                'n' => out.push('\n'),
                '\n' => {
                    while chars.peek().is_some_and(|c| c.is_whitespace()) {
                        chars.next();
                    }
                }
                other => panic!("escape \\{other} not expected"),
            },
            _ => out.push(c),
        }
    }
    panic!("unterminated literal")
}

#[test]
fn the_csv_example_reads_and_the_rust_example_uses_it() {
    let csv = doc_blocks("docs/polars.md", "text")
        .into_iter()
        .find(|b| b.starts_with("re,mach,alpha,cl,cd,cm\n"))
        .expect("the CSV example");
    let sets = read_polar_csv(&csv).unwrap();
    // Two Reynolds numbers, two points each.
    assert_eq!(sets.len(), 2, "{sets:?}");
    let rust = doc_blocks("docs/polars.md", "rust");
    let code = rust
        .iter()
        .find(|b| b.contains("read_polar_csv("))
        .expect("the Rust example");
    let at = code.find("read_polar_csv(").unwrap();
    let literal = rust_literal(&code[at..]);
    assert_eq!(literal, csv);
    assert_eq!(read_polar_csv(&literal).unwrap(), sets);
}

#[test]
fn rust_literal_reads_continuations() {
    assert_eq!(rust_literal("f(\"a\\n\\\n     b\\n\")"), "a\nb\n");
    assert_eq!(rust_literal("\"x\""), "x");
}
