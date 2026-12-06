//! Writing an `.avl` file from its model (task T029, split into T605-T607).
//!
//! The writer is the parser's inverse: parsing what it writes gives the
//! same model back (line numbers and reader warnings aside). Numbers are
//! written in Rust's shortest form that reads back to the same `f64`
//! (`{:?}`: `0.5`, `1e-7`, `1e300`), which AVL's list-directed reads and
//! RAVL's parser take exactly. Every line is checked against the lengths
//! AVL reads ([`crate::lexer::LINE_LENGTH`]).

use std::fmt::Write as _;

use super::{Airfoil, AirfoilSpec, CdCl, Control, Design, Header, Section, Surface, VortexCore};
use crate::lexer::LINE_LENGTH;
use crate::userio::GETFLT_COLUMNS;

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
    /// A line whose numbers run past the last column AVL reads them from:
    /// [`NUMBERS_END`] for `CONTROL` and `DESIGN` lines,
    /// [`GETFLT_COLUMNS`] for the other lines AVL reads with `GETFLT`.
    NumbersTooLong {
        /// The line.
        line: String,
        /// The last column read.
        limit: usize,
    },
    /// An `AFILE` file name that AVL would read differently (a double
    /// quote, a `!`, or leading or trailing blanks in it).
    BadFileName {
        /// The name.
        path: String,
    },
}

/// The last column AVL reads the numbers of a `CONTROL` or `DESIGN` line from.
pub const NUMBERS_END: usize = 120;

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
            WriteError::NumbersTooLong { line, limit } => write!(
                f,
                "line of {} bytes has numbers past column {limit}, where AVL stops \
                 reading them: {line}",
                line.len()
            ),
            WriteError::BadFileName { path } => {
                write!(
                    f,
                    "file name {path:?} would not read back from an .avl file"
                )
            }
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

    /// Append a line AVL reads with `GETFLT`, which reads only its first
    /// `limit` bytes.
    pub(crate) fn numbers(&mut self, line: String, limit: usize) -> Result<(), WriteError> {
        if line.len() > limit {
            return Err(WriteError::NumbersTooLong { line, limit });
        }
        self.line(&line)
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
        out.numbers(
            reals(&[chord_factor, width_factor, source_factor], "CORE factors")?,
            GETFLT_COLUMNS,
        )?;
    }
    Ok(())
}

/// A whole-number count as AVL reads it back with `INT(R + 0.001)`: the
/// number itself, or for a negative count `n - 0.5` (since `INT` cuts
/// towards zero, `-3` would read back as `-2`).
fn count(n: i32) -> String {
    if n >= 0 {
        n.to_string()
    } else {
        format!("{:?}", f64::from(n) - 0.5)
    }
}

/// `Nspanwise Sspace` (or `Nchordwise Cspace`) as written on a line.
fn spacing(n: i32, space: f64, what: &str) -> Result<String, WriteError> {
    Ok(format!("{} {}", count(n), real(space, what)?))
}

/// One `SURFACE` block: the keyword, name and spacing line, the surface
/// keywords that differ from AVL's defaults, a `CDCL` given before the
/// first section, then its sections.
// Writes what ainput.f: INPUT reads (SURFACE block and its keywords)
pub fn write_surface(s: &Surface) -> Result<String, WriteError> {
    let mut out = Out::default();
    surface(&mut out, s)?;
    Ok(out.finish())
}

pub(crate) fn surface(out: &mut Out, s: &Surface) -> Result<(), WriteError> {
    out.line("#==============================================================")?;
    out.line("SURFACE")?;
    out.line(&name_line(&s.name, "surface name")?)?;
    out.comment("Nchordwise  Cspace   [Nspanwise   Sspace]");
    let mut first = spacing(s.n_chord, s.c_space, "Cspace")?;
    if let Some(sp) = &s.span {
        first = format!("{first} {}", spacing(sp.n_span, sp.s_space, "Sspace")?);
    }
    out.numbers(first, GETFLT_COLUMNS)?;
    if let Some(c) = s.component {
        out.line("COMPONENT")?;
        out.line(&c.to_string())?;
    }
    if let Some(y) = s.y_duplicate {
        out.line("YDUPLICATE")?;
        out.line(&real(y, "YDUPLICATE")?)?;
    }
    let bits = |v: &[f64; 3]| v.map(f64::to_bits);
    if bits(&s.scale) != bits(&[1.0; 3]) {
        out.line("SCALE")?;
        out.line(&reals(&s.scale, "SCALE")?)?;
    }
    if bits(&s.translate) != bits(&[0.0; 3]) {
        out.line("TRANSLATE")?;
        out.line(&reals(&s.translate, "TRANSLATE")?)?;
    }
    if s.angle_deg.to_bits() != 0 {
        out.line("ANGLE")?;
        out.line(&real(s.angle_deg, "ANGLE")?)?;
    }
    if !s.wake {
        out.line("NOWAKE")?;
    }
    if !s.albe {
        out.line("NOALBE")?;
    }
    if !s.load {
        out.line("NOLOAD")?;
    }
    if let Some(c) = &s.cdcl {
        cdcl(out, c)?;
    }
    // AVL's LRANGE is cleared by an airfoil keyword that asks for part of
    // the chord, even one a later keyword replaces. When no section's own
    // airfoil does that, an AFILE with a partial range and a file name AVL
    // skips ("Bad quotes in file name") clears it without changing any
    // airfoil.
    let partial = s
        .sections
        .iter()
        .any(|sec| sec.airfoil.as_ref().is_some_and(|a| !a.full_range()));
    let lrange_line = !s.full_range && !partial;
    for (i, sec) in s.sections.iter().enumerate() {
        section(out, sec)?;
        if i == 0 && lrange_line {
            out.comment("partial airfoil range read earlier (clears LRANGE; AVL skips the name)");
            out.line("AFILE 0.0 0.0")?;
            out.line("\"")?;
        }
    }
    Ok(())
}

fn cdcl(out: &mut Out, c: &CdCl) -> Result<(), WriteError> {
    out.line("CDCL")?;
    out.comment("CL1 CD1 CL2 CD2 CL3 CD3");
    let p = c.points;
    out.line(&reals(
        &[p[0][0], p[0][1], p[1][0], p[1][1], p[2][0], p[2][1]],
        "CDCL",
    )?)
}

fn section(out: &mut Out, sec: &Section) -> Result<(), WriteError> {
    out.line("#--------------------------------------------------------------")?;
    out.line("SECTION")?;
    out.comment("Xle Yle Zle Chord Ainc [Nspanwise Sspace]");
    let mut l = reals(
        &[sec.xle[0], sec.xle[1], sec.xle[2], sec.chord, sec.ainc_deg],
        "Xle Yle Zle Chord Ainc",
    )?;
    if let Some(sp) = &sec.span {
        l = format!("{l} {}", spacing(sp.n_span, sp.s_space, "Sspace")?);
    }
    out.numbers(l, GETFLT_COLUMNS)?;
    if let Some(a) = &sec.airfoil {
        airfoil(out, a)?;
    }
    if let Some(c) = sec.claf {
        out.line("CLAF")?;
        out.line(&real(c, "CLAF")?)?;
    }
    if let Some(c) = &sec.cdcl {
        cdcl(out, c)?;
    }
    for c in &sec.controls {
        control(out, c)?;
    }
    for d in &sec.designs {
        design(out, d)?;
    }
    Ok(())
}

fn airfoil(out: &mut Out, a: &AirfoilSpec) -> Result<(), WriteError> {
    let range = match a.x_range {
        Some(r) => format!(" {}", reals(&r, "airfoil x/c range")?),
        None => String::new(),
    };
    match &a.shape {
        Airfoil::Naca(n) => {
            out.line(&format!("NACA{range}"))?;
            out.line(&format!("{n:04}"))?;
        }
        Airfoil::Coordinates(points) => {
            out.line(&format!("AIRFOIL{range}"))?;
            for p in points {
                out.numbers(reals(p, "airfoil coordinate")?, GETFLT_COLUMNS)?;
            }
        }
        Airfoil::File(path) => {
            let bad = path.contains(['"', '!', '\n', '\r'])
                || path.starts_with(' ')
                || path.ends_with(' ');
            if bad {
                return Err(WriteError::BadFileName { path: path.clone() });
            }
            out.line(&format!("AFILE{range}"))?;
            // Quoted, so an empty name and blanks inside read back.
            out.line(&format!("\"{}\"", if path.is_empty() { " " } else { path }))?;
        }
    }
    Ok(())
}

/// A `CONTROL` or `DESIGN` name as AVL reads it: the bytes up to the
/// first blank (all of them, not only the 16 AVL keeps, since AVL matches
/// names on them).
fn variable_name(name: &str, bytes: &[u8], what: &str) -> Result<String, WriteError> {
    let text = std::str::from_utf8(bytes).unwrap_or(name);
    let bad =
        text.is_empty() || text.starts_with(['!', '#']) || text.contains([' ', '!', '\n', '\r']);
    if bad {
        return Err(WriteError::BadName {
            what: what.to_string(),
            name: text.to_string(),
        });
    }
    Ok(text.to_string())
}

fn control(out: &mut Out, c: &Control) -> Result<(), WriteError> {
    out.line("CONTROL")?;
    out.comment("Cname Cgain Xhinge HingeVec SgnDup");
    let name = variable_name(&c.name, &c.name_bytes, "control name")?;
    let h = c.hinge_axis;
    let numbers = reals(
        &[c.gain, c.x_hinge, h[0], h[1], h[2], c.sgn_dup],
        "CONTROL values",
    )?;
    out.numbers(format!("{name} {numbers}"), NUMBERS_END)
}

fn design(out: &mut Out, d: &Design) -> Result<(), WriteError> {
    out.line("DESIGN")?;
    out.comment("Dname Dweight");
    let name = variable_name(&d.name, &d.name_bytes, "design variable name")?;
    out.numbers(
        format!("{name} {}", real(d.weight, "DESIGN weight")?),
        NUMBERS_END,
    )
}
