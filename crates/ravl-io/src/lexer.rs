//! Line tokenizer for AVL's text input files (`.avl`, `.mass`, `.run`).
//!
//! Follows AVL's own rules so RAVL reads files exactly as AVL does:
//!
//! - A line whose **first column** is `!` or `#` is a comment ([`significant_lines`]).
//!   A `#` or `!` after leading blanks does not make a comment line (AVL then
//!   treats the line as an unknown keyword and ignores it).
//! - Blank lines are skipped. Leading blanks are stripped.
//! - A `!` after the first character ends the line (inline comment).
//! - Keywords are matched on their first four characters, case-insensitively
//!   ([`keyword`]), so `SURFACE`, `surf` and `Surfboard` all mean `SURF`.
//! - Numbers are separated by blanks or commas, use Fortran syntax (`1.`, `.5`,
//!   `1.0D-3`), and a `/` ends the list ([`parse_numbers`]).

use std::fmt;

use crate::userio::{Field, GetfltError, Item, ReadError};

/// A parse error at a 1-based line and column.
#[derive(Debug, Clone, PartialEq)]
pub struct LexError {
    /// 1-based line number in the file.
    pub line: usize,
    /// 1-based column (character position) in the original line.
    pub column: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for LexError {}

/// One significant (non-comment, non-blank) input line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line<'a> {
    /// 1-based line number in the file.
    pub number: usize,
    /// The line with leading blanks, the inline `!` comment and trailing blanks removed.
    pub text: &'a str,
    /// 1-based column in the original line where `text` starts.
    pub column: usize,
}

impl<'a> Line<'a> {
    /// The line's 4-character keyword (see [`keyword`]).
    pub fn keyword(&self) -> String {
        keyword(self.text)
    }

    /// All numbers on the line (see [`parse_numbers`]).
    pub fn numbers(&self) -> Result<Vec<f64>, LexError> {
        parse_numbers(self.text, self.number, self.column)
    }

    /// Exactly the first `n` numbers on the line; an error if there are fewer.
    /// Anything after them is ignored, as in a Fortran list-directed `READ`.
    pub fn first_numbers(&self, n: usize) -> Result<Vec<f64>, LexError> {
        let mut v = self.numbers_lenient(n)?;
        if v.len() < n {
            return Err(LexError {
                line: self.number,
                column: self.column + self.text.chars().count(),
                message: format!("expected {n} numbers, found {}", v.len()),
            });
        }
        v.truncate(n);
        Ok(v)
    }

    /// AVL's `GETFLT` with `N = max` ([`crate::userio::getflt_fields`]): the
    /// first `min(fields, max)` fields, counted and read exactly as AVL does.
    /// Returns fewer than `max` values when the line has fewer fields.
    ///
    /// A null field (`1,,2`, `3*`, or a field after `/`) is an error: AVL
    /// would keep whatever value an earlier line left in its array there.
    /// So is a field that is not a number, and a line on which AVL itself
    /// stops with a runtime error (`1 ,2`).
    ///
    /// `max = 0` reads nothing (unlike AVL's `N = 0`, which reads every field:
    /// use [`Line::numbers`] for that).
    // Ported from AVL 3.52 userio.f: GETFLT (with N > 0)
    pub fn getflt(&self, max: usize) -> Result<Vec<f64>, LexError> {
        if max == 0 {
            return Ok(Vec::new());
        }
        let at = |column: usize, message: String| LexError {
            line: self.number,
            column: self.column + column - 1,
            message,
        };
        let fields = crate::userio::getflt_fields(self.text, max).map_err(|e| match e {
            GetfltError::NotANumber { column, text } => {
                at(column, format!("expected a number, found '{text}'"))
            }
            GetfltError::PastEnd { column, .. } => {
                let msg = e.to_string();
                let msg = msg
                    .split_once(": ")
                    .map_or(msg.clone(), |(_, m)| m.to_string());
                at(column, msg)
            }
        })?;
        fields
            .iter()
            .map(|f| {
                f.value.ok_or_else(|| {
                    at(
                        f.column,
                        "empty field: AVL would keep a value from an earlier line here".to_string(),
                    )
                })
            })
            .collect()
    }

    /// A list-directed `READ(LINE,*)` of `items` ([`crate::userio::read_items`]),
    /// as AVL reads most numeric lines. Integers come back as exact `f64`s.
    /// A null item (`,,`, `3*`, or an item after `/`) is an error, since AVL
    /// would keep an older value there.
    pub fn read(&self, items: &[Item]) -> Result<Vec<f64>, LexError> {
        self.read_fields(items)?
            .iter()
            .map(|f| {
                f.value.ok_or_else(|| LexError {
                    line: self.number,
                    column: self.column + f.column - 1,
                    message: "empty field: AVL would keep a value from an earlier line here"
                        .to_string(),
                })
            })
            .collect()
    }

    /// Like [`Line::read`], but with null items as `None` and the reader's own
    /// error kinds (the column inside [`ReadError`] counts from `text`).
    pub fn read_fields(&self, items: &[Item]) -> Result<Vec<Field>, LexError> {
        crate::userio::read_items(self.text, items).map_err(|e| self.read_error(&e))
    }

    /// A [`ReadError`] as a [`LexError`] at its place in the file.
    pub fn read_error(&self, e: &ReadError) -> LexError {
        let (column, message) = match e {
            ReadError::NotANumber { column, text } => {
                (*column, format!("expected a number, found '{text}'"))
            }
            ReadError::NotAnInteger { column, text } => {
                (*column, format!("expected a whole number, found '{text}'"))
            }
            ReadError::EndOfLine { column, wanted } => (
                *column,
                format!("expected {wanted} numbers, the line ends first"),
            ),
        };
        LexError {
            line: self.number,
            column: self.column + column - 1,
            message,
        }
    }

    /// Up to `max` numbers from the start of the line, stopping quietly at the
    /// first token that is not a number once `max` is reached or text follows.
    fn numbers_lenient(&self, max: usize) -> Result<Vec<f64>, LexError> {
        let mut out = Vec::new();
        for tok in tokens(self.text) {
            if out.len() == max {
                break;
            }
            match tok {
                Token::End => break,
                Token::Field(start, s) => out.push(fortran_number(s).ok_or_else(|| LexError {
                    line: self.number,
                    column: self.column + start,
                    message: format!("expected a number, found '{s}'"),
                })?),
            }
        }
        Ok(out)
    }
}

/// Iterate over the significant lines of `src`, numbering lines from 1.
// Ported from AVL 3.52 ainput.f: RDLINE
pub fn significant_lines(src: &str) -> impl Iterator<Item = Line<'_>> {
    src.lines().enumerate().filter_map(|(i, raw)| {
        if raw.starts_with(['!', '#']) || raw.trim().is_empty() {
            return None;
        }
        let stripped = raw.trim_start();
        let lead = raw.len() - stripped.len();
        // An inline '!' ends the line, unless it is the first character (KEXL > 1 in AVL).
        let body = match stripped.find('!') {
            Some(k) if k > 0 => &stripped[..k],
            _ => stripped,
        };
        Some(Line {
            number: i + 1,
            text: body.trim_end(),
            column: raw[..lead].chars().count() + 1,
        })
    })
}

/// The first four characters of `text`, upper-cased and padded with blanks.
// Ported from AVL 3.52 ainput.f: TOUPER (with AVL's KEYWD = LINE(1:4))
pub fn keyword(text: &str) -> String {
    let mut k: String = text
        .chars()
        .take(4)
        .collect::<String>()
        .to_ascii_uppercase();
    while k.chars().count() < 4 {
        k.push(' ');
    }
    k
}

/// Parse every number in `text` (blank- or comma-separated, Fortran syntax).
/// Parsing stops at `!` or `/`. `line` and `column` locate `text` for errors.
// Ported from AVL 3.52 userio.f: GETFLT
pub fn parse_numbers(text: &str, line: usize, column: usize) -> Result<Vec<f64>, LexError> {
    let mut out = Vec::new();
    for tok in tokens(text) {
        match tok {
            Token::End => break,
            Token::Field(start, s) => out.push(fortran_number(s).ok_or_else(|| LexError {
                line,
                column: column + start,
                message: format!("expected a number, found '{s}'"),
            })?),
        }
    }
    Ok(out)
}

/// Parse one number in Fortran syntax: `1`, `1.`, `.5`, `-2.5E3`, `1.0D-3`, `+4d0`.
pub fn fortran_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let ok = t
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | '+' | '-' | 'e' | 'E' | 'd' | 'D'));
    if !ok || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    t.replace(['d', 'D'], "e").parse::<f64>().ok()
}

enum Token<'a> {
    /// A field and its 0-based character offset in the text.
    Field(usize, &'a str),
    /// `!` or `/`: nothing after it is read.
    End,
}

fn tokens(text: &str) -> impl Iterator<Item = Token<'_>> {
    let mut rest = text.char_indices().peekable();
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        while let Some(&(_, c)) = rest.peek() {
            if c == ' ' || c == '\t' || c == ',' {
                rest.next();
            } else {
                break;
            }
        }
        let (start, c) = rest.next()?;
        if c == '!' || c == '/' {
            done = true;
            return Some(Token::End);
        }
        let mut end = start + c.len_utf8();
        while let Some(&(i, c)) = rest.peek() {
            if matches!(c, ' ' | '\t' | ',' | '!' | '/') {
                break;
            }
            end = i + c.len_utf8();
            rest.next();
        }
        let col = text[..start].chars().count();
        Some(Token::Field(col, &text[start..end]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(src: &str) -> Vec<(usize, &str, usize)> {
        significant_lines(src)
            .map(|l| (l.number, l.text, l.column))
            .collect()
    }

    #[test]
    fn skips_comment_lines_in_first_column() {
        let src = "# comment\n! also\nTitle\n";
        assert_eq!(lines(src), [(3, "Title", 1)]);
    }

    #[test]
    fn indented_hash_is_not_a_comment_line() {
        // AVL only checks column 1; the line survives and is later ignored as a keyword.
        assert_eq!(lines("  # not a comment\n"), [(1, "# not a comment", 3)]);
    }

    #[test]
    fn skips_blank_lines() {
        assert_eq!(lines("\n   \n\t\nA\n"), [(4, "A", 1)]);
    }

    #[test]
    fn strips_leading_blanks_and_inline_comment() {
        assert_eq!(lines("   0.5  1.0 ! Mach\n"), [(1, "0.5  1.0", 4)]);
    }

    #[test]
    fn leading_bang_after_blanks_is_kept() {
        // KEXL = 1 in AVL: not truncated.
        assert_eq!(lines("  ! x\n"), [(1, "! x", 3)]);
    }

    #[test]
    fn keeps_hash_inside_line() {
        assert_eq!(lines("Wing #1\n"), [(1, "Wing #1", 1)]);
    }

    #[test]
    fn handles_crlf() {
        assert_eq!(lines("A\r\nB\r\n"), [(1, "A", 1), (2, "B", 1)]);
    }

    #[test]
    fn keyword_uses_four_letters_case_insensitively() {
        assert_eq!(keyword("SURFACE"), "SURF");
        assert_eq!(keyword("surf"), "SURF");
        assert_eq!(keyword("Yduplicate"), "YDUP");
        assert_eq!(keyword("EOF"), "EOF ");
        assert_eq!(keyword(""), "    ");
    }

    #[test]
    fn parses_numbers_with_blanks_and_commas() {
        assert_eq!(
            parse_numbers("1, 2.5   -3e2,4", 1, 1).unwrap(),
            [1.0, 2.5, -300.0, 4.0]
        );
    }

    #[test]
    fn parses_fortran_number_forms() {
        for (s, v) in [
            ("1.", 1.0),
            (".5", 0.5),
            ("-.25", -0.25),
            ("1.0D-3", 1.0e-3),
            ("+4d0", 4.0),
            ("2E+1", 20.0),
        ] {
            assert_eq!(fortran_number(s), Some(v), "{s}");
        }
        for s in ["", "abc", "1x", "-", ".", "inf", "NaN"] {
            assert_eq!(fortran_number(s), None, "{s}");
        }
    }

    #[test]
    fn numbers_stop_at_bang_or_slash() {
        assert_eq!(parse_numbers("1 2 ! 3", 1, 1).unwrap(), [1.0, 2.0]);
        assert_eq!(parse_numbers("1 2 / 3", 1, 1).unwrap(), [1.0, 2.0]);
    }

    #[test]
    fn bad_number_reports_line_and_column() {
        let e = parse_numbers("1.0  x2", 7, 3).unwrap_err();
        assert_eq!((e.line, e.column), (7, 8));
        assert!(e.message.contains("'x2'"));
        assert_eq!(
            e.to_string(),
            "line 7, column 8: expected a number, found 'x2'"
        );
    }

    #[test]
    fn first_numbers_ignores_trailing_text() {
        let src = "  9.0 1.0 15.0  Sref Cref Bref\n";
        let l = significant_lines(src).next().unwrap();
        assert_eq!(l.first_numbers(3).unwrap(), [9.0, 1.0, 15.0]);
        assert!(l.numbers().is_err());
    }

    #[test]
    fn first_numbers_reports_missing_values() {
        let l = significant_lines("1.0 2.0\n").next().unwrap();
        let e = l.first_numbers(3).unwrap_err();
        assert_eq!(e.line, 1);
        assert!(e.message.contains("expected 3 numbers, found 2"));
    }

    #[test]
    fn first_numbers_fails_on_text_where_a_number_is_needed() {
        let l = significant_lines("SURFACE\n").next().unwrap();
        assert!(l.first_numbers(1).is_err());
    }

    #[test]
    fn getflt_reads_up_to_max_fields() {
        let l = significant_lines("12 1.0 26 -1.1 7\n").next().unwrap();
        assert_eq!(l.getflt(4).unwrap(), [12.0, 1.0, 26.0, -1.1]);
        let l = significant_lines("12 1.0\n").next().unwrap();
        assert_eq!(l.getflt(4).unwrap(), [12.0, 1.0]);
        // A non-number among the first `max` fields is an error, as in GETFLT.
        let l = significant_lines("12 1.0 abc\n").next().unwrap();
        assert!(l.getflt(4).is_err());
        assert_eq!(l.getflt(2).unwrap(), [12.0, 1.0]);
    }

    #[test]
    fn reads_vanilla_sample() {
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../reference/avl-3.52/runs/vanilla.avl"),
        )
        .unwrap();
        let ls: Vec<_> = significant_lines(&src).collect();
        assert_eq!(ls[0].text, "Plane Vanilla");
        assert_eq!(ls[1].first_numbers(1).unwrap(), [0.0]);
        assert!(ls.iter().any(|l| l.keyword() == "SURF"));
    }
}
