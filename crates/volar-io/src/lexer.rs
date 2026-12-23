//! Line tokenizer for AVL's text input files (`.avl`, `.mass`, `.run`).
//!
//! Follows AVL's own rules so VOLAR reads files exactly as AVL does:
//!
//! - A line whose **first column** is `!` or `#` is a comment ([`significant_lines`]).
//!   A `#` or `!` after leading blanks does not make a comment line (AVL then
//!   treats the line as an unknown keyword and ignores it).
//! - Blank lines are skipped. Leading blanks are stripped.
//! - A `!` after the first character ends the line (inline comment).
//! - Keywords are matched on their first four characters, case-insensitively
//!   ([`keyword`]), so `SURFACE`, `surf` and `Surfboard` all mean `SURF`.
//! - Numbers are read like AVL reads them: [`Line::read`] for a Fortran
//!   list-directed `READ(LINE,*)` and [`Line::getflt`] for `GETFLT`, both
//!   exact ports of the gfortran rules (see [`crate::userio`]).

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
    /// The line with leading blanks, the inline `!` comment and trailing blanks
    /// removed: AVL's `LINE(1:NLINE)`.
    pub text: &'a str,
    /// The whole line after `STRIP`, including an inline `!` comment: what
    /// AVL's `READ(LINE,*)` reads, since `RDLINE` only shortens `NLINE`.
    /// Starts at the same place as `text`.
    pub full: &'a str,
    /// 1-based column in the original line where `text` starts.
    pub column: usize,
}

impl<'a> Line<'a> {
    /// The 1-based column in the file's line (characters) of the 1-based
    /// byte column `byte_column` of [`Line::full`] (which starts where
    /// `text` does). AVL and VOLAR's readers count bytes; error columns count
    /// characters, which differ after a multi-byte UTF-8 character (T286).
    /// A byte column inside a character gives that character's column; one
    /// past the end counts the bytes past it as columns.
    pub fn column_at(&self, byte_column: usize) -> usize {
        let b = byte_column.saturating_sub(1);
        let mut k = b.min(self.full.len());
        while !self.full.is_char_boundary(k) {
            k -= 1;
        }
        self.column + self.full[..k].chars().count() + (b - b.min(self.full.len()))
    }

    /// The line's 4-character keyword (see [`keyword`]).
    pub fn keyword(&self) -> String {
        keyword(self.text)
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
    /// use [`Line::read_fields`] with a known count for that).
    // Ported from AVL 3.52 userio.f: GETFLT (with N > 0)
    pub fn getflt(&self, max: usize) -> Result<Vec<f64>, LexError> {
        if max == 0 {
            return Ok(Vec::new());
        }
        let at = |column: usize, message: String| LexError {
            line: self.number,
            column: self.column_at(column),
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
    /// Like AVL, it reads [`Line::full`], so an inline `!` comment that
    /// touches a value (`2412!x`), or that stands where a value is still
    /// needed, is an error.
    /// A null item (`,,`, `3*`, or an item after `/`) is an error, since AVL
    /// would keep an older value there.
    pub fn read(&self, items: &[Item]) -> Result<Vec<f64>, LexError> {
        self.read_fields(items)?
            .iter()
            .map(|f| {
                f.value.ok_or_else(|| LexError {
                    line: self.number,
                    column: self.column_at(f.column),
                    message: "empty field: AVL would keep a value from an earlier line here"
                        .to_string(),
                })
            })
            .collect()
    }

    /// Like [`Line::read`], but with null items as `None` and the reader's own
    /// error kinds (the column inside [`ReadError`] counts from `full`, which starts where
    /// `text` does).
    pub fn read_fields(&self, items: &[Item]) -> Result<Vec<Field>, LexError> {
        crate::userio::read_items(self.full, items).map_err(|e| self.read_error(&e))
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
            column: self.column_at(column),
            message,
        }
    }
}

/// Length of AVL's `LINE` buffer in `INPUT` (`CHARACTER*256`): `RDLINE`
/// keeps only this many characters of a line.
pub const LINE_LENGTH: usize = 256;

/// Iterate over the significant lines of `src`, numbering lines from 1,
/// exactly as AVL's `RDLINE` returns them:
///
/// - only the first [`LINE_LENGTH`] characters of a line are read;
/// - a line whose first character is `!` or `#` is a comment;
/// - a line of blanks only is skipped (a tab is not a blank here);
/// - leading and trailing blanks are stripped (`STRIP`), tabs are kept;
/// - a `!` after the first remaining character ends the text, and blanks
///   before it are kept (`NLINE = KEXL-1`).
///
/// [`Line::text`] is AVL's `LINE(1:NLINE)`. AVL counts bytes; this counts
/// characters, which is the same for ASCII and Latin-1 text. For UTF-8
/// text use [`significant_lines_in`]. Lines are split as gfortran splits
/// records ([`records`]).
// Ported from AVL 3.52 ainput.f: RDLINE
pub fn significant_lines(src: &str) -> impl Iterator<Item = Line<'_>> {
    significant_lines_in(src, true)
}

/// Where AVL cuts `text` after `len` bytes: the byte index in `text` to
/// keep up to, and, when the cut falls inside a UTF-8 character, that
/// character with the number of its bytes AVL keeps and its length. With
/// `latin1` every character is one byte, as in a file read as Latin-1.
pub fn avl_cut(text: &str, len: usize, latin1: bool) -> (usize, Option<(char, usize, usize)>) {
    let mut used = 0;
    for (b, c) in text.char_indices() {
        let w = if latin1 { 1 } else { c.len_utf8() };
        if used + w > len {
            let split = (used < len).then_some((c, len - used, w));
            return (b, split);
        }
        used += w;
    }
    (text.len(), None)
}

/// [`significant_lines`] for text read as UTF-8 (`latin1` false) or as
/// Latin-1 (`latin1` true): only the first [`LINE_LENGTH`] bytes AVL reads
/// of a line are kept, so in UTF-8 text a line with multi-byte characters
/// is cut at AVL's byte position. A character the cut splits is dropped
/// whole (AVL keeps its first bytes, which are not text); see
/// [`split_line_warnings`].
// Ported from AVL 3.52 ainput.f: RDLINE (READ(LUN,'(A)') LINE, CHARACTER*256)
pub fn significant_lines_in(src: &str, latin1: bool) -> impl Iterator<Item = Line<'_>> {
    records(src).enumerate().filter_map(move |(i, raw)| {
        let line = &raw[..avl_cut(raw, LINE_LENGTH, latin1).0];
        if line.starts_with(['!', '#']) || line.bytes().all(|b| b == b' ') {
            return None;
        }
        let stripped = line.trim_start_matches(' ');
        let lead = line.len() - stripped.len();
        let body = stripped.trim_end_matches(' ');
        // An inline '!' ends the line, unless it is the first character (KEXL > 1 in AVL).
        let text = match body.find('!') {
            Some(k) if k > 0 => &body[..k],
            _ => body,
        };
        Some(Line {
            number: i + 1,
            text,
            full: body,
            column: lead + 1,
        })
    })
}

/// A warning for each line of UTF-8 text whose character at AVL's
/// [`LINE_LENGTH`]-byte cut is split by it: AVL keeps that character's first
/// bytes, which are not text, and VOLAR drops it
/// ([`significant_lines_in`]). Comment and blank lines are left out.
pub fn split_line_warnings(src: &str) -> Vec<crate::Warning> {
    records(src)
        .enumerate()
        .filter_map(|(i, raw)| {
            let (cut, split) = avl_cut(raw, LINE_LENGTH, false);
            let (c, k, w) = split?;
            let line = &raw[..cut];
            if line.starts_with(['!', '#']) || line.bytes().all(|b| b == b' ') {
                return None;
            }
            Some(crate::Warning {
                line: i + 1,
                message: format!(
                    "the line is longer than {LINE_LENGTH} bytes; AVL cuts it inside '{c}' \
                     (keeping {k} of its {w} UTF-8 bytes, which are not text); VOLAR drops that \
                     character"
                ),
            })
        })
        .collect()
}

/// The records (lines) of a text file, split the way the gfortran-built
/// AVL's formatted `READ`s split them: a record ends at `\n`, at `\r\n`
/// (Windows line ends) or at a lone `\r` (old Mac line ends, or a stray
/// carriage return), and a terminator at the very end of the file does not
/// start another record. So `a\rb` is two lines, as in AVL, where
/// [`str::lines`] would see one line holding a `\r`.
// Matches libgfortran's formatted sequential READ (checked by the records probe)
pub fn records(text: &str) -> impl Iterator<Item = &str> + '_ {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let Some(k) = rest.find(['\n', '\r']) else {
            return Some(std::mem::take(&mut rest));
        };
        let record = &rest[..k];
        let terminator = if rest[k..].starts_with("\r\n") { 2 } else { 1 };
        rest = &rest[k + terminator..];
        Some(record)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(src: &str) -> Vec<(usize, &str, usize)> {
        significant_lines(src)
            .map(|l| (l.number, l.text, l.column))
            .collect()
    }

    /// T286: error columns count characters after multi-byte characters
    /// (2, 3 and 4 UTF-8 bytes), for GETFLT and list-directed reads, and
    /// for a line with leading blanks.
    #[test]
    fn error_columns_count_characters() {
        for (pre, chars) in [
            ("", 0),
            ("\u{e9}", 1),
            ("\u{20ac}\u{e9}", 2),
            ("\u{1f600}\u{20ac}\u{e9}a", 4),
        ] {
            for lead in ["", "   "] {
                // GETFLT: "<lead>1 <pre>x 3" fails on the second field.
                let src = format!("{lead}1 {pre}x 3\n");
                let l = significant_lines_in(&src, false).next().unwrap();
                assert_eq!(l.getflt(3).unwrap_err().column, lead.len() + 3, "{src:?}");
                // A list-directed read of the same line fails there too.
                let e = l.read(&[Item::Real, Item::Real]).unwrap_err();
                assert_eq!(e.column, lead.len() + 3, "{src:?}");
                // After a name with multi-byte characters (as CONTROL and
                // DESIGN lines are read): "<lead>n<pre> 2 y" fails on y.
                let name = format!("n{pre}");
                let src = format!("{lead}{name} 2 y\n");
                let l = significant_lines_in(&src, false).next().unwrap();
                let rest = Line {
                    number: l.number,
                    text: &l.text[name.len()..],
                    full: &l.full[name.len()..],
                    column: l.column_at(name.len() + 1),
                };
                assert_eq!(rest.column, lead.len() + 2 + chars);
                let e = rest.read(&[Item::Real, Item::Real]).unwrap_err();
                assert_eq!(e.column, lead.len() + chars + 5, "{src:?}");
                let e = rest.getflt(2).unwrap_err();
                assert_eq!(e.column, lead.len() + chars + 5, "{src:?}");
            }
        }
    }

    proptest::proptest! {
        /// For ASCII lines a byte column is the character column; for any
        /// line, column_at counts the characters before the byte.
        #[test]
        fn column_at_counts_characters(
            lead in 0usize..4,
            body in proptest::collection::vec(proptest::sample::select(vec!['a', '1', ' ', '\u{e9}', '\u{20ac}', '\u{1f600}']), 1..40),
        ) {
            let text: String = std::iter::once('x').chain(body).collect();
            let src = format!("{}{text}\n", " ".repeat(lead));
            let l = significant_lines_in(&src, false).next().unwrap();
            for (b, _) in l.full.char_indices() {
                let want = l.column + l.full[..b].chars().count();
                proptest::prop_assert_eq!(l.column_at(b + 1), want);
                if l.full.is_ascii() {
                    proptest::prop_assert_eq!(l.column_at(b + 1), l.column + b);
                }
            }
        }
    }

    #[test]
    fn column_at_examples() {
        let src = "  a\u{e9}b c\n";
        let l = significant_lines_in(src, false).next().unwrap();
        assert_eq!(l.column, 3);
        // Bytes of "a\u{e9}b c": a=1, \u{e9}=2-3, b=4, ' '=5, c=6.
        let got: Vec<usize> = (1..=8).map(|b| l.column_at(b)).collect();
        assert_eq!(got, [3, 4, 4, 5, 6, 7, 8, 9]);
        // ASCII: byte and character columns agree.
        let l = significant_lines_in(" abc\n", false).next().unwrap();
        assert_eq!(
            (1..=5).map(|b| l.column_at(b)).collect::<Vec<_>>(),
            [2, 3, 4, 5, 6]
        );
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
    fn skips_blank_lines_but_not_tab_lines() {
        // RDLINE's LINE.EQ.' ' is false for a tab: AVL returns the tab line
        // (and later ignores it as an unknown keyword). Checked by the probe.
        assert_eq!(lines("\n   \n\t\nA\n"), [(3, "\t", 1), (4, "A", 1)]);
    }

    #[test]
    fn strips_leading_blanks_and_inline_comment() {
        // NLINE = KEXL-1: the blanks before the '!' stay (checked by the probe).
        assert_eq!(lines("   0.5  1.0 ! Mach\n"), [(1, "0.5  1.0 ", 4)]);
        assert_eq!(lines("   0.5  1.0   \n"), [(1, "0.5  1.0", 4)]);
        assert_eq!(lines(" \t0.5\t\n"), [(1, "\t0.5\t", 2)]);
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
    fn full_keeps_the_inline_comment_that_text_drops() {
        let ls: Vec<_> = significant_lines("  2412 ! c  \n2412!x\n  !a!b\nab\n").collect();
        let got: Vec<(&str, &str)> = ls.iter().map(|l| (l.text, l.full)).collect();
        assert_eq!(
            got,
            [
                ("2412 ", "2412 ! c"),
                ("2412", "2412!x"),
                ("!a!b", "!a!b"),
                ("ab", "ab")
            ]
        );
        for l in &ls {
            assert!(l.full.starts_with(l.text));
        }
    }

    #[test]
    fn read_ignores_text_after_the_items_it_needs() {
        let src = "  9.0 1.0 15.0  Sref Cref Bref\n";
        let l = significant_lines(src).next().unwrap();
        assert_eq!(l.read(&[Item::Real; 3]).unwrap(), [9.0, 1.0, 15.0]);
        let e = l.read(&[Item::Real; 4]).unwrap_err();
        assert_eq!(
            e.to_string(),
            "line 1, column 17: expected a number, found 'Sref'"
        );
    }

    #[test]
    fn read_reports_missing_values_and_text_with_line_and_column() {
        let l = significant_lines("\n  1.0 2.0\n").next().unwrap();
        assert_eq!(
            l.read(&[Item::Real; 3]).unwrap_err().to_string(),
            "line 2, column 10: expected 3 numbers, the line ends first"
        );
        let l = significant_lines("SURFACE\n").next().unwrap();
        assert_eq!(
            l.read(&[Item::Real]).unwrap_err().to_string(),
            "line 1, column 1: expected a number, found 'SURFACE'"
        );
        let l = significant_lines("   1.0  x2\n").next().unwrap();
        assert_eq!(
            l.read(&[Item::Real; 2]).unwrap_err().to_string(),
            "line 1, column 9: expected a number, found 'x2'"
        );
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
        assert_eq!(ls[1].read(&[Item::Real]).unwrap(), [0.0]);
        assert!(ls.iter().any(|l| l.keyword() == "SURF"));
    }
}
