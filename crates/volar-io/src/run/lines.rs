//! Line classes of a `.run` file, exactly as AVL's `RUNGET` (`avl.f`) sorts
//! them (task T180).
//!
//! `RUNGET` reads each line into an 80-character `LINE` (longer lines are
//! cut) and looks for the first `:`, `->` and `=`:
//!
//! - a `:` starts run case `IR`, read list-directed from the three columns
//!   before it (`LINE(KCOL-3:KCOL-1)`); the run-case title is the rest of the
//!   line, cut to 40 characters (`RTITLE`) and stripped of blanks. An index
//!   outside `1..=NRMAX` prints AVL's message and makes the following lines
//!   ignored until the next header. A null index (`,`, `/`) keeps the
//!   previous `IR`;
//! - before the first valid header every line is ignored;
//! - otherwise `->` and `=` together make a constraint line, `=` alone a
//!   parameter line, and any other line is skipped.
//!
//! The names and values on constraint and parameter lines are left as text
//! here; matching them and reading the values are tasks T181 and T182.
//!
//! Two places where AVL's own behaviour is not usable, and what VOLAR does:
//!
//! - a blank index field (`Run case   : x`): gfortran's `READ` hits the end of
//!   the field and AVL stops with "Fortran runtime error: End of file". VOLAR
//!   returns [`RunLine::IndexMissing`].
//! - a `:` in columns 1 to 3: AVL reads bytes in front of `LINE`, which is
//!   undefined (the reference build gave a read error for `1: t` and `7:t`,
//!   case 12 for `12: t` and index 0 for ` 1: t`). VOLAR reads the missing
//!   columns as blanks, so `1:` and `12:` are cases 1 and 12.

use crate::userio::{Item, ReadError, read_items};

/// Largest run-case index (`NRMAX` in `AVL.INC`).
pub const NRMAX: i64 = 25;

/// Length of `RUNGET`'s `LINE`: columns past it are not read.
pub const LINE_LEN: usize = 80;

/// Length of a run-case title (`RTITLE`, `CHARACTER*40`).
pub const TITLE_LEN: usize = 40;

/// What one line of a `.run` file is to `RUNGET`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunLine {
    /// A header that starts (or starts again) run case `index`, with its
    /// title (`RTITLE(IR)(1:NRT)`).
    Case { index: usize, title: String },
    /// A header whose index is outside `1..=NRMAX`; AVL prints
    /// [`out_of_range_message`] and ignores lines up to the next header.
    OutOfRange { index: i64 },
    /// A header whose index is not an integer: AVL stops reading the file
    /// with its read-error message (task T182).
    ReadError,
    /// A header with a blank index field: AVL stops with a runtime error.
    IndexMissing,
    /// A line while no valid run case is open.
    Ignored,
    /// `->` and `=`: the text before `->` (`LINE(1:KARR-1)`), between `->`
    /// and `=` (`LINE(KARR+2:KEQU-1)`, empty when `=` comes first) and after
    /// `=` (`LINE(KEQU+1:80)`), not yet stripped.
    Constraint {
        variable: String,
        constraint: String,
        value: String,
    },
    /// `=` without `->`: the text before `=` (`LINE(1:KEQU-1)`) and after
    /// it (`LINE(KEQU+1:80)`), not yet stripped.
    Parameter { name: String, value: String },
    /// A line inside a run case with no `:`, no `=` (a blank line, a dashed
    /// rule, a lone `->`).
    Other,
}

/// AVL's message for a run-case index outside `1..=NRMAX`
/// (`WRITE(*,*) 'RUNGET:  Run case array limit NRMAX exceeded:', IR`).
pub fn out_of_range_message(index: i64) -> String {
    format!(" RUNGET:  Run case array limit NRMAX exceeded:{index:>12}")
}

/// `RUNGET`'s state between lines: the current run case `IR` (0 when none
/// is open).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunLines {
    ir: i64,
}

/// Position of the first `needle` in `hay` (Fortran `INDEX`, 0-based).
fn index(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// AVL's bytes as text: each byte one character (U+0000 to U+00FF) for a
/// file read as Latin-1 ([`crate::text::decode`]), UTF-8 otherwise. A UTF-8
/// character that RUNGET's cuts (80 bytes per line, 40 per title, 12 or 8
/// per name) split at the end is dropped: AVL keeps its first bytes, which
/// are not text (T233).
pub fn text_of(bytes: &[u8], latin1: bool) -> String {
    if latin1 {
        return bytes.iter().map(|&b| char::from(b)).collect();
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(e) if e.error_len().is_none() => {
            String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned()
        }
        Err(_) => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `hay[from..to]` as text ([`text_of`]), empty when `to <= from` (a
/// zero-length Fortran substring).
fn piece(hay: &[u8], from: usize, to: usize, latin1: bool) -> String {
    if to <= from {
        return String::new();
    }
    text_of(&hay[from..to.min(hay.len())], latin1)
}

/// `STRIP`: drop leading and trailing blanks (not tabs).
fn strip(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    let end = s.iter().rposition(|&c| c != b' ').map_or(start, |e| e + 1);
    &s[start..end]
}

impl RunLines {
    /// State before the first line: no run case open.
    pub fn new() -> Self {
        Self::default()
    }

    /// The current run case `IR` (0 when none is open).
    pub fn current(&self) -> i64 {
        self.ir
    }

    /// Classify one line (without its line end) and update the state.
    // Ported from AVL 3.52 avl.f: RUNGET (line loop, labels 10-30)
    pub fn next_line(&mut self, line: &str) -> RunLine {
        self.next_line_bytes(line.as_bytes(), false)
    }

    /// [`RunLines::next_line`] on a line's own bytes, cut and searched as
    /// AVL's bytes (T233); `latin1` says how the file's text was read
    /// ([`crate::text::decode`]) and so how the pieces become text
    /// ([`text_of`]).
    pub fn next_line_bytes(&mut self, line: &[u8], latin1: bool) -> RunLine {
        let line = &line[..line.len().min(LINE_LEN)];
        let kcol = index(line, b":");
        let karr = index(line, b"->");
        let kequ = index(line, b"=");
        if let Some(kcol) = kcol {
            // LINE(KCOL-3:KCOL-1), with columns before 1 read as blanks.
            let mut field = vec![b' '; 3usize.saturating_sub(kcol)];
            field.extend_from_slice(&line[kcol.saturating_sub(3)..kcol]);
            let field = String::from_utf8_lossy(&field).into_owned();
            match read_items(&field, &[Item::Integer]) {
                Ok(f) => {
                    if let Some(v) = f[0].value {
                        self.ir = v as i64;
                    }
                }
                Err(ReadError::EndOfLine { .. }) => return RunLine::IndexMissing,
                Err(_) => return RunLine::ReadError,
            }
            if !(1..=NRMAX).contains(&self.ir) {
                let index = self.ir;
                self.ir = 0;
                return RunLine::OutOfRange { index };
            }
            let rest = &line[kcol + 1..];
            let title = strip(&rest[..rest.len().min(TITLE_LEN)]);
            return RunLine::Case {
                index: self.ir as usize,
                title: text_of(title, latin1),
            };
        }
        if self.ir == 0 {
            return RunLine::Ignored;
        }
        match (karr, kequ) {
            (Some(karr), Some(kequ)) => RunLine::Constraint {
                variable: piece(line, 0, karr, latin1),
                constraint: piece(line, karr + 2, kequ, latin1),
                value: piece(line, kequ + 1, line.len(), latin1),
            },
            (None, Some(kequ)) => RunLine::Parameter {
                name: piece(line, 0, kequ, latin1),
                value: piece(line, kequ + 1, line.len(), latin1),
            },
            _ => RunLine::Other,
        }
    }
}

/// For a run-case header read as UTF-8: where AVL's cut of the title
/// splits a character at its end, the number of leftover bytes VOLAR drops
/// ([`text_of`]) and the limit that cut it: [`TITLE_LEN`] bytes of title or
/// [`LINE_LEN`] columns of line (task T654). `None` for a title that ends on
/// a whole character, for a line that is no header, and for bytes that are
/// not UTF-8 before the cut.
pub fn title_cut(line: &[u8]) -> Option<(usize, usize)> {
    let full_len = line.len();
    let line = &line[..line.len().min(LINE_LEN)];
    let kcol = index(line, b":")?;
    let rest = &line[kcol + 1..];
    let limit = if rest.len() > TITLE_LEN {
        TITLE_LEN
    } else if full_len > LINE_LEN {
        LINE_LEN
    } else {
        return None;
    };
    let title = strip(&rest[..rest.len().min(TITLE_LEN)]);
    match std::str::from_utf8(title) {
        Err(e) if e.error_len().is_none() => Some((title.len() - e.valid_up_to(), limit)),
        _ => None,
    }
}

/// Classify every line of a `.run` file's text, as `RUNGET` would if it
/// went on after a read error (it stops there; see [`RunLine::ReadError`]).
pub fn classify(text: &str) -> Vec<RunLine> {
    let mut state = RunLines::new();
    text.lines().map(|l| state.next_line(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_of_reads_latin1_and_drops_a_cut_utf8_character() {
        assert_eq!(text_of(b"caf\xe9", true), "caf\u{e9}");
        assert_eq!(text_of("caf\u{e9}".as_bytes(), false), "caf\u{e9}");
        assert_eq!(text_of(b"caf\xc3", false), "caf");
        assert_eq!(text_of(b"\xe2\x82", false), "");
        // Bytes that are not UTF-8 inside the text (not a cut) stay visible.
        assert_eq!(text_of(b"a\xffb", false), "a\u{fffd}b");
    }

    #[test]
    fn latin1_lines_are_cut_on_bytes() {
        // 39 Latin-1 bytes before ' 1:': the colon is column 42, inside the
        // 80-byte LINE, and the index field is the bytes 39-41 (AVL: a read
        // error); read as UTF-8 text, the same line would be 81 bytes.
        let mut line = vec![0xe9u8; 39];
        line.extend_from_slice(b" 1: t");
        assert_eq!(
            RunLines::new().next_line_bytes(&line, true),
            RunLine::ReadError
        );
        // A title cut to 40 bytes: 38 'A' after the blank, then one of the
        // three Latin-1 bytes.
        let mut line = b" Run case  1: ".to_vec();
        line.extend_from_slice(&[b'A'; 38]);
        line.extend_from_slice(b"\xe9\xe9\xe9xyz");
        let RunLine::Case { title, .. } = RunLines::new().next_line_bytes(&line, true) else {
            panic!()
        };
        assert_eq!(title, format!("{}\u{e9}", "A".repeat(38)));
    }

    #[test]
    fn out_of_range_message_matches_avl() {
        // Printed by the reference AVL for ` Run case   0:` (T180 scenario).
        assert_eq!(
            out_of_range_message(0),
            " RUNGET:  Run case array limit NRMAX exceeded:           0"
        );
        assert_eq!(
            out_of_range_message(-99),
            " RUNGET:  Run case array limit NRMAX exceeded:         -99"
        );
    }

    #[test]
    fn colon_in_first_columns_reads_blanks_in_front() {
        let mut r = RunLines::new();
        assert_eq!(
            r.next_line("1: t"),
            RunLine::Case {
                index: 1,
                title: "t".into()
            }
        );
        assert_eq!(
            r.next_line("12:"),
            RunLine::Case {
                index: 12,
                title: String::new()
            }
        );
        assert_eq!(r.next_line(":x"), RunLine::IndexMissing);
        assert_eq!(r.current(), 12);
        assert_eq!(
            r.next_line(",:x"),
            RunLine::Case {
                index: 12,
                title: "x".into()
            }
        );
        assert_eq!(r.next_line("a:"), RunLine::ReadError);
    }
}
