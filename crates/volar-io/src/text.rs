//! Input text as AVL reads it: bytes.
//!
//! AVL reads its files byte by byte, and its column limits (80, 40, 16, ...)
//! count bytes. VOLAR reads UTF-8 text as characters (with the non-ASCII
//! warning, since a limit can then cut differently from AVL), and any other
//! text as Latin-1: one character per byte, so every limit cuts exactly
//! where AVL's does.

use std::borrow::Cow;

/// Text decoded from a file's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded<'a> {
    /// The text.
    pub text: Cow<'a, str>,
    /// `true` when the bytes were not UTF-8 and were read as Latin-1, one
    /// character per byte.
    pub latin1: bool,
}

/// `bytes` as UTF-8 if they are valid UTF-8, otherwise as Latin-1 (each
/// byte the character with that code, U+0000 to U+00FF).
pub fn decode(bytes: &[u8]) -> Decoded<'_> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Decoded {
            text: Cow::Borrowed(s),
            latin1: false,
        },
        Err(_) => Decoded {
            text: Cow::Owned(bytes.iter().map(|&b| char::from(b)).collect()),
            latin1: true,
        },
    }
}

/// Text read back as Latin-1 bytes: each character U+0000 to U+00FF as its
/// byte, or `None` if the text has a character beyond U+00FF.
pub fn latin1_bytes(text: &str) -> Option<Vec<u8>> {
    text.chars().map(|c| u8::try_from(c).ok()).collect()
}

/// Read a file's text with [`decode`].
pub fn read_text(path: &std::path::Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(decode(&bytes).text.into_owned())
}

/// Read the `AFILE` or `BFILE` file `name` of a `.avl` file in folder
/// `dir` (an absolute name as it is), as AVL opens it: the text, or why it
/// can't be read, followed by the path tried and the folder it was looked
/// for in (task T622): `<OS message>; tried <path>, in folder <folder>`
/// (`in the current folder` when the `.avl` file's folder is empty), the
/// path with the system's own separators.
pub fn read_shape_file(dir: &std::path::Path, name: &str) -> Result<String, String> {
    let path = dir.join(name);
    read_text(&path).map_err(|e| {
        // Rebuilt from its components, so the message shows the system's
        // own separators whatever mix the folder and name were written
        // with (`tests/data` inside a Windows path, or a path from a
        // `file:` URI in the language server).
        let path: std::path::PathBuf = path.components().collect();
        let folder = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => format!("folder {}", p.display()),
            _ => "the current folder".to_string(),
        };
        format!("{e}; tried {}, in {folder}", path.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_stays_utf8_and_anything_else_is_latin1() {
        let d = decode("Aile \u{e9}".as_bytes());
        assert_eq!((d.text.as_ref(), d.latin1), ("Aile \u{e9}", false));
        assert!(matches!(d.text, Cow::Borrowed(_)));
        let d = decode(b"Aile \xe9");
        assert_eq!((d.text.as_ref(), d.latin1), ("Aile \u{e9}", true));
        assert_eq!(d.text.chars().count(), 6);
        // Every byte value maps to its own character.
        let all: Vec<u8> = (0..=255).collect();
        let d = decode(&all);
        assert!(d.latin1);
        assert_eq!(d.text.chars().count(), 256);
        assert_eq!(latin1_bytes(&d.text).unwrap(), all);
        assert_eq!(decode(b"").text, "");
        assert!(!decode(b"").latin1);
        assert_eq!(latin1_bytes("\u{221e}"), None);
    }
}
