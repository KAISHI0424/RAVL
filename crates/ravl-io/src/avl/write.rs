//! Writing an `.avl` file from its model (task T029, split into T605-T607).
//!
//! The writer is the parser's inverse: parsing what it writes gives the
//! same model back (line numbers and reader warnings aside). Numbers are
//! written in Rust's shortest form that reads back to the same `f64`
//! (`{:?}`: `0.5`, `1e-7`, `1e300`), which AVL's list-directed reads and
//! RAVL's parser take exactly. Every line is checked against the lengths
//! AVL reads ([`crate::lexer::LINE_LENGTH`]).

use std::fmt::Write as _;

use super::{Header, VortexCore};
use crate::lexer::LINE_LENGTH;

/// Why a model can't be written as an `.avl` file that reads back the same.
#[derive(Debug, Clone, PartialEq)]
pub enum WriteError {
    /// A name or title AVL would read differently: empty, starting with a
    /// comment character (`!` or `#`), holding a `!` or a line break, or
    /// with leading or trailing blanks.
    BadName {
        /// What the name is ("the title", "surface name", ...).
        what: String,
        /// The name.
        name: String,
    },
    /// A number that AVL can't read back (NaN or infinite).
    NotFinite {
        /// Which value.
        what: String,
    },
    /// A line longer than AVL reads ([`LINE_LENGTH`] bytes).
    LineTooLong {
        /// The line.
        line: String,
    },
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::BadName { what, name } => {
                write!(f, "{what} {name:?} would not read back from an .avl file")
            }
            WriteError::NotFinite { what } => write!(f, "{what} is not a finite number"),
            WriteError::LineTooLong { line } => write!(
                f,
                "line of {} bytes is longer than AVL reads ({LINE_LENGTH}): {line}",
                line.len()
            ),
        }
    }
}

impl std::error::Error for WriteError {}

/// Lines of an `.avl` file under construction.
#[derive(Debug, Default)]
pub(crate) struct Out {
    text: String,
}

impl Out {
    /// Append one line, checking its length.
    pub(crate) fn line(&mut self, line: &str) -> Result<(), WriteError> {
        if line.len() > LINE_LENGTH {
            return Err(WriteError::LineTooLong {
                line: line.to_string(),
            });
        }
        self.text.push_str(line);
        self.text.push('\n');
        Ok(())
    }

    /// Append a comment line (`#` and the text).
    pub(crate) fn comment(&mut self, text: &str) {
        let _ = writeln!(self.text, "#{text}");
    }

    pub(crate) fn finish(self) -> String {
        self.text
    }
}

/// `x` in the shortest form that reads back exactly.
pub(crate) fn real(x: f64, what: &str) -> Result<String, WriteError> {
    if !x.is_finite() {
        return Err(WriteError::NotFinite {
            what: what.to_string(),
        });
    }
    Ok(format!("{x:?}"))
}

/// Several numbers separated by blanks.
pub(crate) fn reals(xs: &[f64], what: &str) -> Result<String, WriteError> {
    let parts: Result<Vec<String>, WriteError> = xs.iter().map(|&x| real(x, what)).collect();
    Ok(parts?.join(" "))
}

/// A name or title line, checked to read back unchanged.
pub(crate) fn name_line(name: &str, what: &str) -> Result<String, WriteError> {
    let bad = name.is_empty()
        || name.starts_with(['!', '#'])
        || name.contains(['!', '\n', '\r'])
        || name.starts_with(' ')
        || name.ends_with(' ');
    if bad {
        return Err(WriteError::BadName {
            what: what.to_string(),
            name: name.to_string(),
        });
    }
    Ok(name.to_string())
}

/// The header lines: title, Mach, symmetry, reference quantities, the
/// optional `CDp` line, and a `CORE` block when the model has one.
// Writes what ainput.f: INPUT reads (header part, CORE keyword)
pub fn write_header(h: &Header) -> Result<String, WriteError> {
    let mut out = Out::default();
    header(&mut out, h)?;
    Ok(out.finish())
}

pub(crate) fn header(out: &mut Out, h: &Header) -> Result<(), WriteError> {
    out.line(&name_line(&h.title, "the title")?)?;
    out.comment("Mach");
    out.line(&real(h.mach, "Mach")?)?;
    out.comment("IYsym IZsym Zsym");
    out.line(&format!(
        "{} {} {}",
        h.iysym,
        h.izsym,
        real(h.zsym, "Zsym")?
    ))?;
    out.comment("Sref Cref Bref");
    out.line(&reals(&[h.sref, h.cref, h.bref], "Sref Cref Bref")?)?;
    out.comment("Xref Yref Zref");
    out.line(&reals(&h.xyz_ref, "Xref Yref Zref")?)?;
    if let Some(cdp) = h.cdp {
        out.comment("CDp");
        out.line(&real(cdp, "CDp")?)?;
    }
    if let Some(VortexCore {
        chord_factor,
        width_factor,
        source_factor,
    }) = h.core
    {
        out.line("CORE")?;
        out.line(&reals(
            &[chord_factor, width_factor, source_factor],
            "CORE factors",
        )?)?;
    }
    Ok(())
}
