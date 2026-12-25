//! Flap tables from a section-polar side file (T1594): lines
//! `flap CONTROL, DEG = FILE; DEG = FILE; ...` beside
//! [`crate::polar::read_side_file`]'s, one polar file per deflection
//! (degrees, increasing) of the control, for
//! [`crate::decamber::flapped_sections`]. Not in AVL.

use std::path::Path;

use volar_io::avl::AvlFile;

use crate::decamber::{DecamberError, FlapTable, FlapTableProblem};
use crate::polar::{SideFileError, SpanPolars, read_side_file, read_table_text, side_file_swept};

/// The word a flap line starts with.
pub const FLAP_KEYWORD: &str = "flap";

/// A control's flap table read from a side file.
#[derive(Debug, Clone, PartialEq)]
pub struct SideFlap {
    /// The control, from 0 in [`AvlFile::control_names`]' order.
    pub control: usize,
    /// Its polars per deflection.
    pub table: FlapTable,
}

/// What is wrong with a side file's flap line
/// ([`SideFileError::Flap`]).
#[derive(Debug, Clone, PartialEq)]
pub enum FlapLineProblem {
    /// The reader has no use for flap tables ([`read_side_file`]).
    NotUsed,
    /// The side file also has the `swept` line: simple sweep theory would
    /// turn a flap's polars too, by a hinge line's sweep nobody gave.
    Swept,
    /// Not `flap CONTROL, DEG = FILE; DEG = FILE; ...`.
    Syntax,
    /// No control of the `.avl` file has this name; and the end of the
    /// message, the one meant or nothing (T2981).
    UnknownControl(String, String),
    /// A control named on an earlier line, this one.
    Repeated(usize),
    /// A deflection that is not a finite number, as written.
    Deflection(String),
    /// A file with several polars (Reynolds and Mach numbers): which one the
    /// deflection has is open.
    Several {
        /// The file's path as tried.
        path: std::path::PathBuf,
        /// How many it holds.
        count: usize,
    },
    /// The deflections or the polars' rows don't make a table.
    Table(FlapTableProblem),
}

impl std::fmt::Display for FlapLineProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotUsed => write!(
                f,
                "flap tables are only read by `volar stall`, `volar solve --decamber` and `volar check`"
            ),
            Self::Swept => write!(f, "flap tables don't go with the `swept` line"),
            Self::Syntax => write!(
                f,
                "expected `flap control, degrees = polar file; degrees = polar file; ...`"
            ),
            Self::UnknownControl(name, hint) => {
                write!(f, "no control is named {name}{hint}")
            }
            Self::Repeated(first) => {
                write!(f, "this control already has a flap table (line {first})")
            }
            Self::Deflection(text) => write!(f, "{text:?} is not a deflection in degrees"),
            Self::Several { path, count } => write!(
                f,
                "{}: {count} polars; a flap table takes one per deflection",
                path.display()
            ),
            Self::Table(p) => write!(f, "{}", DecamberError::BadFlapTable(*p)),
        }
    }
}

/// The part after `flap` when the side-file line `text` is a flap line: it
/// starts with that word, and no surface has the name before its first
/// comma.
pub(crate) fn flap_line<'a>(text: &'a str, file: &AvlFile) -> Option<&'a str> {
    let text = text.trim();
    let name = text.split(',').next().unwrap_or_default().trim();
    let rest = text.strip_prefix(FLAP_KEYWORD)?;
    let word = rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace() || c == ',');
    (word && file.surfaces.iter().all(|s| s.name != name)).then_some(rest)
}

/// [`read_side_file`] of a side file that may also hold flap lines, and
/// their tables in line order.
///
/// # Errors
/// [`SideFileError`], for the first line that is refused.
pub fn read_side_file_with_flaps(
    text: &str,
    file: &AvlFile,
    dir: &Path,
) -> Result<(SpanPolars, Vec<SideFlap>), SideFileError> {
    // The other lines keep their numbers.
    let (mut others, mut lines) = (String::new(), Vec::new());
    for (i, l) in text.lines().enumerate() {
        match flap_line(l, file) {
            Some(rest) => lines.push((i + 1, rest)),
            None => others.push_str(l),
        }
        others.push('\n');
    }
    let polars = read_side_file(&others, file, dir);
    let flaps = match lines.first() {
        Some(&(line, _)) if side_file_swept(text) => {
            let problem = FlapLineProblem::Swept;
            Err(SideFileError::Flap { line, problem })
        }
        _ => read_flaps(&lines, file, dir),
    };
    match (polars, flaps) {
        (Ok(polars), Ok(flaps)) => Ok((polars, flaps)),
        (Err(a), Err(b)) => Err(if b.line() < a.line() { b } else { a }),
        (Err(e), _) | (_, Err(e)) => Err(e),
    }
}

/// The tables of the flap lines (number, text after `flap`).
fn read_flaps(
    lines: &[(usize, &str)],
    file: &AvlFile,
    dir: &Path,
) -> Result<Vec<SideFlap>, SideFileError> {
    let names = file.control_names();
    let mut out: Vec<SideFlap> = Vec::new();
    let mut lines_of = vec![0; names.len()];
    for &(line, rest) in lines {
        let refuse = |problem| SideFileError::Flap { line, problem };
        let syntax = || refuse(FlapLineProblem::Syntax);
        let (name, entries) = rest.split_once(',').ok_or_else(syntax)?;
        let name = name.trim();
        if name.is_empty() || entries.contains(',') {
            return Err(syntax());
        }
        let control = names.iter().position(|n| *n == name).ok_or_else(|| {
            let hint = volar_io::sweep::name_hint(name, &names);
            refuse(FlapLineProblem::UnknownControl(name.to_string(), hint))
        })?;
        if lines_of[control] != 0 {
            return Err(refuse(FlapLineProblem::Repeated(lines_of[control])));
        }
        lines_of[control] = line;
        let (mut deflections, mut polars) = (Vec::new(), Vec::new());
        for entry in entries.split(';') {
            let (degrees, polar) = entry.split_once('=').ok_or_else(syntax)?;
            let (degrees, polar) = (degrees.trim(), polar.trim());
            if degrees.is_empty() || polar.is_empty() {
                return Err(syntax());
            }
            let value = degrees.parse::<f64>().ok().filter(|d| d.is_finite());
            deflections.push(
                value.ok_or_else(|| refuse(FlapLineProblem::Deflection(degrees.to_string())))?,
            );
            let path = dir.join(polar);
            let unread = |message: String| SideFileError::Csv {
                line,
                path: path.clone(),
                message,
            };
            let text = std::fs::read_to_string(&path).map_err(|e| unread(e.to_string()))?;
            let mut sets = read_table_text(&text).map_err(unread)?;
            if sets.len() != 1 {
                let count = sets.len();
                return Err(refuse(FlapLineProblem::Several { path, count }));
            }
            polars.append(&mut sets);
        }
        let table = FlapTable::new(deflections, polars).map_err(|e| match e {
            DecamberError::BadFlapTable(p) => refuse(FlapLineProblem::Table(p)),
            other => unreachable!("not a flap table's problem: {other}"),
        })?;
        out.push(SideFlap { control, table });
    }
    Ok(out)
}

/// The side-file line that gives the control `control` a flap table: each
/// deflection (degrees) with its polar file's name. `None` for a line that
/// would not read back: no deflection, one that is not finite, a name that
/// is empty, starts or ends with a space, or holds a comma or, for a file,
/// a semicolon.
#[must_use]
pub fn write_flap_line(control: &str, polars: &[(f64, &str)]) -> Option<String> {
    let plain = |n: &str| !n.is_empty() && n.trim() == n && !n.contains([',', '\n', '\r']);
    let entries: Option<Vec<String>> = polars
        .iter()
        .map(|&(degrees, name)| {
            let fits = degrees.is_finite() && plain(name) && !name.contains(';');
            fits.then(|| format!("{degrees} = {name}"))
        })
        .collect();
    let entries = entries.filter(|e| !e.is_empty() && plain(control))?;
    Some(format!(
        "{FLAP_KEYWORD} {control}, {}\n",
        entries.join("; ")
    ))
}
