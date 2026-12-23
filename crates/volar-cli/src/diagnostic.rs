//! Friendly error reports (T610): a refused `.avl` file's error shown with
//! the file name, line and column, the offending source line and a marker
//! under the column, rendered by `miette` without colours or Unicode
//! drawing so that every terminal and log shows the same text.

use miette::{
    GraphicalReportHandler, GraphicalTheme, LabeledSpan, MietteDiagnostic, NamedSource, Report,
    ThemeCharacters, ThemeStyles,
};
use volar_io::lexer::LexError;

/// The byte range in `text` that `e` points at: the token (up to the next
/// blank, tab or line end) that starts at `e.column` (1-based characters)
/// of line `e.line` (1-based). A column past the line's end points at its
/// end; a line past the file's end points at the file's end. Both give an
/// empty range.
pub fn span(text: &str, e: &LexError) -> std::ops::Range<usize> {
    let mut start = 0;
    for _ in 1..e.line {
        match text[start..].find('\n') {
            Some(n) => start += n + 1,
            None => return text.len()..text.len(),
        }
    }
    let line_end = text[start..].find('\n').map_or(text.len(), |n| start + n);
    let line = text[start..line_end].trim_end_matches('\r');
    let at = line
        .char_indices()
        .nth(e.column.saturating_sub(1))
        .map_or(line.len(), |(b, _)| b);
    let len = line[at..].find([' ', '\t']).unwrap_or(line.len() - at);
    start + at..start + at + len
}

/// `e` in `name` (whose text is `text`) as a report: the message, then
/// `name:line:column` and the source line with the token underlined.
pub fn render(name: &str, text: &str, e: &LexError) -> String {
    let range = span(text, e);
    let label = LabeledSpan::new_with_span(None, range.start..range.end);
    let diagnostic = MietteDiagnostic::new(e.message.clone()).with_labels([label]);
    // The header gives VOLAR's own line and column (characters, as AVL's
    // lines count them), not miette's (which counts bytes).
    let source = NamedSource::new(format!("{name}:{}:{}", e.line, e.column), text.to_string());
    let report = Report::new(diagnostic).with_source_code(source);
    let mut out = String::new();
    GraphicalReportHandler::new_themed(GraphicalTheme {
        characters: ThemeCharacters::ascii(),
        styles: ThemeStyles::none(),
    })
    // AVL's messages are long: never wrap them.
    .with_width(10_000)
    .with_links(false)
    .without_primary_span_start()
    .render_report(&mut out, report.as_ref())
    .expect("writing to a String");
    out
}

/// The part of [`render`] under its message line: the location header and
/// the source lines with the marker. `volar check` prints it under its
/// one-line `file:line:column: error: message`.
pub fn snippet(name: &str, text: &str, e: &LexError) -> String {
    let r = render(name, text, e);
    r.split_once('\n')
        .map_or(String::new(), |(_, rest)| rest.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(line: usize, column: usize) -> LexError {
        LexError {
            line,
            column,
            message: "expected a number, found 'x'".to_string(),
        }
    }

    #[test]
    fn span_is_the_token_at_the_column() {
        let text = "Title\n0.0\n0 0 x1 4\nlast";
        assert_eq!(&text[span(text, &err(3, 5))], "x1");
        assert_eq!(&text[span(text, &err(3, 1))], "0");
        assert_eq!(&text[span(text, &err(1, 1))], "Title");
        assert_eq!(&text[span(text, &err(4, 2))], "ast");
        // Past the line's end, and past the file's end: empty, at the end.
        assert_eq!(span(text, &err(3, 20)), 18..18);
        assert_eq!(span(text, &err(9, 1)), text.len()..text.len());
        // Column 0 (no column known) is the line's start.
        assert_eq!(&text[span(text, &err(2, 0))], "0.0");
    }

    #[test]
    fn span_counts_characters_and_skips_cr_and_tabs() {
        let text = "a\r\n\u{e9}\u{e9} 2\u{e9}\tz\r\nx";
        assert_eq!(&text[span(text, &err(2, 4))], "2\u{e9}");
        assert_eq!(&text[span(text, &err(2, 7))], "z");
        // The line's end is before its CR.
        assert_eq!(span(text, &err(1, 5)), 1..1);
        assert_eq!(span(text, &err(2, 99)), 13..13);
    }

    #[test]
    fn report_shows_file_line_column_and_marker() {
        let text = "Title\n0.0\n0 0 x1 4\n";
        let r = render("w.avl", text, &err(3, 5));
        assert_eq!(
            r,
            "  x expected a number, found 'x'\n   ,-[w.avl:3:5]\n 2 | 0.0\n 3 | 0 0 x1 4\n   :     ^^\n   `----\n"
        );
    }

    fn render_at(text: &str, line: usize, column: usize) -> String {
        render("f.avl", text, &err(line, column))
    }

    #[test]
    fn snippet_drops_the_message_line() {
        assert_eq!(
            snippet("w.avl", "Title\n0.0\n0 0 x1 4\n", &err(3, 5)),
            "   ,-[w.avl:3:5]\n 2 | 0.0\n 3 | 0 0 x1 4\n   :     ^^\n   `----\n"
        );
    }

    #[test]
    fn reports_for_awkward_places() {
        let head = "  x expected a number, found 'x'\n";
        // Tabs are shown as spaces up to the next stop of 4, and the marker
        // follows them.
        assert_eq!(
            render_at("a\n\tx\t2y z\n", 2, 4),
            format!(
                "{head}   ,-[f.avl:2:4]\n 1 | a\n 2 |     x   2y z\n   :         ^^\n   `----\n"
            )
        );
        // Columns count characters, not bytes; CR LF line ends.
        assert_eq!(
            render_at("a\r\n\u{e9}\u{e9} 2\u{e9}\r\nq\r\n", 2, 4),
            format!(
                "{head}   ,-[f.avl:2:4]\n 1 | a\n 2 | \u{e9}\u{e9} 2\u{e9}\n   :    ^^\n 3 | q\n   `----\n"
            )
        );
        // Past the line's end: the marker sits after the last character,
        // and the header keeps VOLAR's column.
        assert_eq!(
            render_at("a\nb 2\n", 2, 9),
            format!("{head}   ,-[f.avl:2:9]\n 1 | a\n 2 | b 2\n   :    ^\n   `----\n")
        );
        // Past the file's end (a file that ends too early): the last lines.
        assert_eq!(
            render_at("a\nb", 7, 1),
            format!("{head}   ,-[f.avl:7:1]\n 1 | a\n 2 | b\n   `----\n")
        );
        assert_eq!(
            render_at("", 1, 1),
            format!("{head}   ,-[f.avl:1:1]\n   `----\n")
        );
    }

    /// Found by CI (proptest): the marker under the second of two equal
    /// lines.
    #[test]
    fn marker_under_the_second_of_two_equal_lines() {
        assert_eq!(
            render_at("\u{e9}\n\u{e9}\n-", 2, 1),
            "  x expected a number, found 'x'\n   ,-[f.avl:2:1]\n 1 | \u{e9}\n 2 | \u{e9}\n   : ^\n 3 | -\n   `----\n"
        );
    }

    proptest::proptest! {
        /// On lines of blank-separated tokens (no tabs), the marker starts
        /// under the column's character and is as long as its token, and
        /// the header names the line and column.
        #[test]
        fn marker_sits_under_the_column(
            lines in proptest::collection::vec(
                proptest::collection::vec("[a-z0-9.\u{e9}-]{1,6}", 1..6), 1..6),
            pick in 0usize..1000,
            blanks in 1usize..4,
        ) {
            let sep = " ".repeat(blanks);
            let text: Vec<String> = lines.iter().map(|l| l.join(&sep)).collect();
            let text = text.join("\n");
            let line = pick % lines.len();
            let tok = pick % lines[line].len();
            let column = 1 + lines[line][..tok]
                .iter()
                .map(|t| t.chars().count() + blanks)
                .sum::<usize>();
            let r = render_at(&text, line + 1, column);
            let header = format!(",-[f.avl:{}:{}]", line + 1, column);
            proptest::prop_assert!(r.contains(&header), "{}", r);
            // With its line number: two lines can have the same text.
            let shown = format!(" {} | {}\n", line + 1, text.lines().nth(line).unwrap());
            let at = r.find(&shown).unwrap();
            let marker = r[at + shown.len()..].lines().next().unwrap();
            let width = (line + 1).to_string().len().max(text.lines().count().min(line + 2).to_string().len());
            let prefix = format!("{}: ", " ".repeat(width + 2));
            let marks = marker.strip_prefix(&prefix).unwrap();
            let carets = lines[line][tok].chars().count();
            proptest::prop_assert_eq!(
                marks,
                format!("{}{}", " ".repeat(column - 1), "^".repeat(carets))
            );
        }
    }
}
