//! A message a reader reports while it keeps going.
//!
//! AVL prints a message and carries on when it meets a line it cannot use (an
//! unknown keyword, a bad number). VOLAR's readers collect these as
//! [`Warning`]s instead of printing them, so every reader shares this type and
//! a caller can show the warnings of several files in one list.

use std::fmt;

/// A message AVL prints while reading, such as a skipped line or a value it
/// replaced. Reading continues after it.
///
/// Warnings sort by line number, then by message.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Warning {
    /// 1-based line number.
    pub line: usize,
    /// Why the line was skipped.
    pub message: String,
}

impl Warning {
    /// A warning for 1-based `line`.
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for Warning {
    /// `line <n>: <message>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Insert `w` among `warnings` (kept in line order) after any on the same line.
pub(crate) fn insert_in_line_order(warnings: &mut Vec<Warning>, w: Warning) {
    let at = warnings.partition_point(|x| x.line <= w.line);
    warnings.insert(at, w);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::TypeId;
    use std::collections::HashSet;

    #[test]
    fn new_sets_both_fields() {
        let w = Warning::new(7, "unknown keyword");
        assert_eq!(w.line, 7);
        assert_eq!(w.message, "unknown keyword");
        assert_eq!(w, Warning::new(7, String::from("unknown keyword")));
    }

    #[test]
    fn display_is_line_then_message() {
        assert_eq!(
            Warning::new(12, "bad data line ignored: 3 numbers").to_string(),
            "line 12: bad data line ignored: 3 numbers"
        );
        assert_eq!(Warning::new(0, "").to_string(), "line 0: ");
        assert_eq!(
            Warning::new(usize::MAX, "x").to_string(),
            format!("line {}: x", usize::MAX)
        );
    }

    #[test]
    fn sorts_by_line_then_message() {
        let mut ws = vec![
            Warning::new(3, "b"),
            Warning::new(1, "z"),
            Warning::new(3, "a"),
            Warning::new(2, "m"),
        ];
        ws.sort();
        assert_eq!(
            ws,
            [
                Warning::new(1, "z"),
                Warning::new(2, "m"),
                Warning::new(3, "a"),
                Warning::new(3, "b"),
            ]
        );
    }

    #[test]
    fn equal_warnings_hash_equal() {
        let set: HashSet<Warning> = [
            Warning::new(1, "a"),
            Warning::new(1, "a"),
            Warning::new(1, "b"),
            Warning::new(2, "a"),
        ]
        .into_iter()
        .collect();
        assert_eq!(set.len(), 3);
    }

    #[test]
    fn avl_and_mass_readers_share_the_type() {
        // `volar_io::avl::Warning` stays available and is this very type, and
        // the `.mass` reader returns the same type.
        assert_eq!(TypeId::of::<crate::avl::Warning>(), TypeId::of::<Warning>());
        let avl = crate::avl::parse_avl("t\n0\n0 0 0\n1 1 1\n0 0 0\nBOGUS\n").unwrap();
        let mass = crate::mass::parse_mass("1.0 0 0 0\n1 x 2\n");
        let mut all: Vec<Warning> = avl.warnings;
        all.extend(mass.warnings);
        all.sort();
        assert_eq!(
            all,
            [
                Warning::new(2, "bad data line ignored: expected a number, found 'x'"),
                Warning::new(6, "line ignored: BOGUS"),
            ]
        );
        assert_eq!(
            all.iter().map(ToString::to_string).collect::<Vec<_>>(),
            [
                "line 2: bad data line ignored: expected a number, found 'x'",
                "line 6: line ignored: BOGUS",
            ]
        );
    }

    #[test]
    fn insertion_keeps_line_order() {
        let mut ws = vec![
            Warning::new(2, "a"),
            Warning::new(5, "b"),
            Warning::new(5, "c"),
        ];
        insert_in_line_order(&mut ws, Warning::new(5, "x"));
        insert_in_line_order(&mut ws, Warning::new(1, "y"));
        insert_in_line_order(&mut ws, Warning::new(9, "z"));
        let got: Vec<_> = ws.iter().map(|w| (w.line, w.message.as_str())).collect();
        assert_eq!(
            got,
            [(1, "y"), (2, "a"), (5, "b"), (5, "c"), (5, "x"), (9, "z")]
        );
    }
}
