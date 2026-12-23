//! An open document's text, kept in sync with the editor's edits (T502).
//!
//! LSP positions count lines from 0 and characters in UTF-16 code units, so a
//! character outside the Basic Multilingual Plane counts 2. Line ends are
//! `\n`, `\r\n` or `\r`, as the LSP specification says.

use lsp_types::{Position, Range, TextDocumentContentChangeEvent};

/// One open document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    text: String,
    version: i32,
}

/// An edit that does not fit the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditError(pub String);

impl Document {
    /// A document as the editor opened it.
    pub fn new(text: String, version: i32) -> Self {
        Self { text, version }
    }

    /// The current text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The editor's version number of the current text.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// Apply the changes of one `didChange` notification, in order, and take
    /// its version. A change without a range replaces the whole text.
    /// On an error the document is left unchanged.
    pub fn apply(
        &mut self,
        changes: &[TextDocumentContentChangeEvent],
        version: i32,
    ) -> Result<(), EditError> {
        let mut text = self.text.clone();
        for change in changes {
            match change.range {
                None => text = change.text.clone(),
                Some(range) => {
                    let start = offset(&text, range.start)?;
                    let end = offset(&text, range.end)?;
                    if end < start {
                        return Err(EditError(format!(
                            "edit range ends before it starts: {range:?}"
                        )));
                    }
                    text.replace_range(start..end, &change.text);
                }
            }
        }
        self.text = text;
        self.version = version;
        Ok(())
    }
}

/// Byte offsets where each line starts (line ends `\n`, `\r\n` or `\r`).
fn line_starts(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut starts = vec![0];
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => starts.push(i + 1),
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                i += 1;
                starts.push(i + 1);
            }
            b'\r' => starts.push(i + 1),
            _ => {}
        }
        i += 1;
    }
    starts
}

/// The byte offset of an LSP position. A character past the end of its line
/// means the end of the line (the specification's rule); a line past the end
/// of the text is an error.
pub fn offset(text: &str, pos: Position) -> Result<usize, EditError> {
    let starts = line_starts(text);
    let line = pos.line as usize;
    let Some(&start) = starts.get(line) else {
        return Err(EditError(format!(
            "line {line} is past the end of the document ({} lines)",
            starts.len()
        )));
    };
    let end = starts.get(line + 1).map_or(text.len(), |&next| {
        // Exclude the line end itself.
        let body = &text[start..next];
        start + body.trim_end_matches(['\n', '\r']).len()
    });
    let mut units = 0u32;
    for (i, ch) in text[start..end].char_indices() {
        if units >= pos.character {
            return Ok(start + i);
        }
        units += ch.len_utf16() as u32;
    }
    Ok(end)
}

/// The LSP position of a byte offset (which must be a char boundary).
pub fn position(text: &str, offset: usize) -> Position {
    let starts = line_starts(text);
    let line = starts.partition_point(|&s| s <= offset) - 1;
    let character = text[starts[line]..offset]
        .chars()
        .map(|c| c.len_utf16() as u32)
        .sum();
    Position::new(line as u32, character)
}

/// The LSP range of a byte range.
pub fn range(text: &str, start: usize, end: usize) -> Range {
    Range::new(position(text, start), position(text, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(sl: u32, sc: u32, el: u32, ec: u32, text: &str) -> TextDocumentContentChangeEvent {
        TextDocumentContentChangeEvent {
            range: Some(Range::new(Position::new(sl, sc), Position::new(el, ec))),
            range_length: None,
            text: text.to_string(),
        }
    }

    #[test]
    fn offsets_count_utf16_units_and_every_line_end() {
        let t = "ab\r\nc\u{1F600}d\re\nf";
        assert_eq!(line_starts(t), vec![0, 4, 11, 13]);
        assert_eq!(offset(t, Position::new(0, 2)).unwrap(), 2);
        assert_eq!(offset(t, Position::new(1, 1)).unwrap(), 5);
        // The emoji is 2 UTF-16 units and 4 bytes.
        assert_eq!(offset(t, Position::new(1, 3)).unwrap(), 9);
        // Past the end of a line clamps to the line end, before "\r".
        assert_eq!(offset(t, Position::new(1, 99)).unwrap(), 10);
        assert_eq!(offset(t, Position::new(3, 1)).unwrap(), 14);
        assert_eq!(
            offset(t, Position::new(4, 0)).unwrap_err(),
            EditError("line 4 is past the end of the document (4 lines)".into())
        );
        assert_eq!(position(t, 9), Position::new(1, 3));
        assert_eq!(position(t, 0), Position::new(0, 0));
        assert_eq!(position(t, 14), Position::new(3, 1));
        assert_eq!(position("", 0), Position::new(0, 0));
    }

    #[test]
    fn edits_apply_in_order_and_take_the_version() {
        let mut d = Document::new("SURFACE\nWing\n".into(), 1);
        d.apply(&[change(1, 0, 1, 4, "Tail"), change(0, 4, 0, 7, "")], 5)
            .unwrap();
        assert_eq!(d.text(), "SURF\nTail\n");
        assert_eq!(d.version(), 5);
        d.apply(
            &[TextDocumentContentChangeEvent {
                range: None,
                range_length: None,
                text: "new".into(),
            }],
            6,
        )
        .unwrap();
        assert_eq!(d.text(), "new");
    }

    #[test]
    fn a_bad_edit_leaves_the_document_unchanged() {
        let mut d = Document::new("abc\n".into(), 1);
        let err = d
            .apply(&[change(0, 0, 0, 1, "x"), change(0, 2, 0, 1, "")], 2)
            .unwrap_err();
        assert!(err.0.starts_with("edit range ends before it starts"));
        assert_eq!(d, Document::new("abc\n".into(), 1));
        assert!(d.apply(&[change(7, 0, 7, 0, "x")], 2).is_err());
        assert_eq!(d.version(), 1);
    }
}
