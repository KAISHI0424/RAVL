//! Parser for AVL's machine-readable (MRF) output files and `.eig` eigenvalue files.
//!
//! An MRF file starts with four header lines (kind, `VERSION x`, description, title),
//! then data lines of the form `numbers... | label`. The label's names, after the last
//! `:` if there is one, are separated by commas and match the numbers one to one.
//! A label ending in `*` (like `CLd*`) names a vector with one value per control.
//! `CONTROL`/`DESIGN` blocks give a count line, then `value name` lines.
//! `# control vars` / `# design vars` give a count, then one name per line.
//!
//! The per-surface, per-strip and per-element listings (`SURF`, `STRP`,
//! `ELE`, `BODY`, `HINGE`, `CNC`, `VM`; [`LISTING_KINDS`]) repeat their
//! labels and have rows without one, so they are read as a list of rows
//! ([`MrfFile::rows`]) instead.

use std::collections::BTreeMap;

use crate::DataError;

/// One MRF output file (`FT` total forces, `ST` stability derivatives, ...).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MrfFile {
    /// First line: `TOT`, `DERMATS`, ...
    pub kind: String,
    /// Format version from the `VERSION` line.
    pub version: String,
    /// Configuration title (fourth line), trimmed.
    pub title: String,
    /// Free-text lines that carry no numbers (axis orientation, run case name, headings).
    pub text: Vec<String>,
    /// Named single values, e.g. `CLtot`, `Alpha`, `CLa`, `# surfaces`.
    pub scalars: BTreeMap<String, f64>,
    /// Named value lists, e.g. `CLd*` (one value per control variable).
    pub vectors: BTreeMap<String, Vec<f64>>,
    /// Control variable settings from a `CONTROL` block (name, value), in order.
    pub controls: Vec<(String, f64)>,
    /// Design variable settings from a `DESIGN` block (name, value), in order.
    pub designs: Vec<(String, f64)>,
    /// Control variable names from a `# control vars` list (stability files).
    pub control_names: Vec<String>,
    /// Design variable names from a `# design vars` list (stability files).
    pub design_names: Vec<String>,
    /// The numeric rows of a listing file ([`LISTING_KINDS`]), in order.
    pub rows: Vec<MrfRow>,
}

/// The kinds of MRF file read as rows: their labels repeat (per surface,
/// strip, element or control) or are missing.
pub const LISTING_KINDS: [&str; 7] = ["SURF", "STRP", "ELE", "BODY", "HINGE", "CNC", "VM"];

/// One numeric line of a listing file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MrfRow {
    /// The line number (from 1).
    pub line: usize,
    /// The leading numbers (integers and reals).
    pub values: Vec<f64>,
    /// Words after the numbers and before the `|` (the control name of a
    /// hinge-moment row), joined by single blanks.
    pub name: String,
    /// The label after the `|`, trimmed (empty for a row without one).
    pub label: String,
}

/// A listing file's lines after the head: numeric lines become rows, the
/// others text. The head is the id and version, plus the title for `VM`.
fn parse_listing(f: &mut MrfFile, lines: &[&str]) -> Result<(), DataError> {
    let start = if f.kind == "VM" { 4 } else { 2 };
    if f.kind != "VM" {
        f.title.clear();
    }
    for (k, line) in lines.iter().enumerate().skip(start) {
        let lineno = k + 1;
        // MRFBODY writes 40 NUL bytes as the body's name.
        let trimmed = line.trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if trimmed.is_empty() {
            continue;
        }
        let (front, label) = match line.split_once('|') {
            Some((a, b)) => (a, Some(b.trim())),
            None => (*line, None),
        };
        let tokens: Vec<&str> = front.split_whitespace().collect();
        let n = tokens
            .iter()
            .take_while(|t| fortran_number(t).is_some())
            .count();
        if n == 0 {
            if label.is_some() {
                return err(lineno, "a labelled line without numbers");
            }
            f.text.push(trimmed.to_string());
            continue;
        }
        if label.is_none() && n < tokens.len() {
            // A title or name that starts with a number.
            f.text.push(trimmed.to_string());
            continue;
        }
        f.rows.push(MrfRow {
            line: lineno,
            values: tokens[..n]
                .iter()
                .map(|t| number(t, lineno))
                .collect::<Result<_, _>>()?,
            name: tokens[n..].join(" "),
            label: label.unwrap_or("").to_string(),
        });
    }
    Ok(())
}

impl MrfFile {
    /// A named single value.
    pub fn scalar(&self, name: &str) -> Option<f64> {
        self.scalars.get(name).copied()
    }

    /// A named vector.
    pub fn vector(&self, name: &str) -> Option<&[f64]> {
        self.vectors.get(name).map(Vec::as_slice)
    }
}

/// One eigenvalue from an `.eig` file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eigenvalue {
    /// Run case index (1-based, as in AVL).
    pub run_case: usize,
    /// Real part (1/s).
    pub re: f64,
    /// Imaginary part (rad/s).
    pub im: f64,
}

fn err<T>(line: usize, msg: impl Into<String>) -> Result<T, DataError> {
    Err(DataError(format!("line {line}: {}", msg.into())))
}

fn number(tok: &str, line: usize) -> Result<f64, DataError> {
    fortran_number(tok).ok_or_else(|| DataError(format!("line {line}: not a number: '{tok}'")))
}

/// A number as AVL's MRF files write it: Rust's syntax, or a Fortran `ES`
/// field with a three-digit exponent and no `E` (`1.5+300`).
pub fn fortran_number(tok: &str) -> Option<f64> {
    tok.parse::<f64>().ok().or_else(|| fortran_exponent(tok))
}

/// A Fortran `ES` field whose exponent has three digits drops the `E`
/// (`1.5+300`, `-2.0-123`): read it with the `E` put back.
fn fortran_exponent(tok: &str) -> Option<f64> {
    let at = tok
        .char_indices()
        .skip(1)
        .filter(|(_, c)| *c == '+' || *c == '-')
        .map(|(k, _)| k)
        .last()?;
    let (mantissa, exponent) = tok.split_at(at);
    if mantissa.ends_with(['E', 'e']) || exponent.len() != 4 {
        return None;
    }
    format!("{mantissa}E{exponent}").parse().ok()
}

/// A line of AVL's `40(ES23.15)` values without a label: the first part
/// of a row of more than 40 per-variable values, which Fortran's format
/// reversion breaks before the label (every token has a decimal point and
/// is at least 20 characters long).
fn continuation(line: &str, lineno: usize) -> Option<Vec<f64>> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.is_empty() || line.contains('|') {
        return None;
    }
    if !tokens.iter().all(|t| t.contains('.') && t.len() >= 20) {
        return None;
    }
    tokens.iter().map(|t| number(t, lineno).ok()).collect()
}

/// Parse an MRF file's contents.
pub fn parse_mrf(src: &str) -> Result<MrfFile, DataError> {
    let lines: Vec<&str> = src.lines().collect();
    if lines.len() < 4 {
        return err(lines.len(), "file too short for an MRF header");
    }
    let mut f = MrfFile {
        kind: lines[0].trim().to_string(),
        version: lines[1]
            .trim()
            .strip_prefix("VERSION")
            .map(|v| v.trim().to_string())
            .ok_or_else(|| DataError("line 2: expected VERSION".into()))?,
        title: lines[3].trim().to_string(),
        ..MrfFile::default()
    };
    if LISTING_KINDS.contains(&f.kind.as_str()) {
        parse_listing(&mut f, &lines)?;
        return Ok(f);
    }
    let mut i = 4;
    // Values of a row broken over several lines, waiting for its label.
    let mut pending: Vec<f64> = Vec::new();
    while i < lines.len() {
        let lineno = i + 1;
        let line = lines[i];
        i += 1;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "CONTROL" || trimmed == "DESIGN" {
            let Some(count_line) = lines.get(i) else {
                return err(lineno, "missing count after block keyword");
            };
            let n: usize = count_line
                .trim()
                .parse()
                .or_else(|_| err(i + 1, "expected a count"))?;
            i += 1;
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                let Some(l) = lines.get(i) else {
                    return err(i, "block ended early");
                };
                let mut parts = l.split_whitespace();
                let value = number(parts.next().unwrap_or(""), i + 1)?;
                let name = parts.collect::<Vec<_>>().join(" ");
                items.push((name, value));
                i += 1;
            }
            if trimmed == "CONTROL" {
                f.controls = items;
            } else {
                f.designs = items;
            }
            continue;
        }
        if let Some(values) = continuation(line, lineno) {
            pending.extend(values);
            continue;
        }
        let Some((nums, label)) = line.split_once('|') else {
            if !pending.is_empty() {
                return err(lineno, "a row of values ended without its label");
            }
            f.text.push(trimmed.to_string());
            continue;
        };
        let mut values = std::mem::take(&mut pending);
        for t in nums.split_whitespace() {
            values.push(number(t, lineno)?);
        }
        let label = label.trim();
        if label.starts_with('#') {
            let [count] = values[..] else {
                return err(lineno, "count line must have one number");
            };
            f.scalars.insert(label.to_string(), count);
            let names = match label {
                "# control vars" => Some(&mut f.control_names),
                "# design vars" => Some(&mut f.design_names),
                _ => None,
            };
            if let Some(names) = names {
                for _ in 0..count as usize {
                    let Some(l) = lines.get(i) else {
                        return err(i, "name list ended early");
                    };
                    names.push(l.trim().to_string());
                    i += 1;
                }
            }
            continue;
        }
        // Names follow the last ':' (if any) and are separated by commas. Inner spaces are
        // collapsed, so `Neutral point  Xnp` becomes the single name `Neutral point Xnp`.
        let names_part = label.rsplit_once(':').map_or(label, |(_, n)| n);
        let names: Vec<String> = names_part
            .split(',')
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        if names.len() == 1 && names[0].ends_with('*') {
            f.vectors.insert(names[0].clone(), values);
        } else if names.len() == values.len() {
            for (n, v) in names.into_iter().zip(values) {
                f.scalars.insert(n, v);
            }
        } else {
            return err(
                lineno,
                format!("{} values but {} names", values.len(), names.len()),
            );
        }
    }
    if !pending.is_empty() {
        return err(lines.len(), "the file ended inside a row of values");
    }
    Ok(f)
}

/// Parse an `.eig` file written by AVL's MODE > W command.
pub fn parse_eig(src: &str) -> Result<Vec<Eigenvalue>, DataError> {
    let mut out = Vec::new();
    for (k, line) in src.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let toks: Vec<&str> = t.split_whitespace().collect();
        if toks.len() < 3 {
            return err(k + 1, "expected run case, real and imaginary parts");
        }
        let run_case = toks[0]
            .parse::<usize>()
            .or_else(|_| err(k + 1, "bad run case index"))?;
        out.push(Eigenvalue {
            run_case,
            re: number(toks[1], k + 1)?,
            im: number(toks[2], k + 1)?,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_files_are_read_as_rows() {
        let hm = "HINGE\nVERSION 1.0\nStandard axis orientation\n 1.0E+00  2.0E+00      | Sref, Cref\n\
                     2  | # controls\n 3.5E-01  flap  up        | Control Hinge Moments : Chinge, Control\n";
        let f = parse_mrf(hm).unwrap();
        assert_eq!(f.title, "");
        assert_eq!(f.text, ["Standard axis orientation"]);
        assert_eq!(f.rows.len(), 3);
        assert_eq!(f.rows[2].values, [0.35]);
        assert_eq!(f.rows[2].name, "flap up");
        assert_eq!(f.rows[2].line, 6);
        assert!(f.scalars.is_empty());

        let cn = "CNC\nVERSION 1.0\nStrip Loadings:  XM\n  1   | # strips\n 1.0E+00 -2.5+300\n";
        let f = parse_mrf(cn).unwrap();
        assert_eq!(f.rows[1].values, [1.0, -2.5e300]);
        assert_eq!(f.rows[1].label, "");

        // A body name of NUL bytes is skipped; a name starting with a digit is text.
        let fb = "BODY\nVERSION 1.0\n\0\0\0\n2 fuselage\n";
        let f = parse_mrf(fb).unwrap();
        assert!(f.rows.is_empty());
        assert_eq!(f.text, ["2 fuselage"]);

        let bad = "VM\nVERSION 1.0\nShear\nTitle\nroot | 2Y/Bref\n";
        assert_eq!(
            parse_mrf(bad).unwrap_err().0,
            "line 5: a labelled line without numbers"
        );
    }

    const SMALL: &str = "TOT\nVERSION 1.0\nVortex Lattice Output -- Total Forces\n Demo  \n\
     5      | # surfaces\n\
     1.0E+01  2.0E+00 | Sref, Cref\n\
    Standard axis orientation\n\
     3.0 4.0 5.0 | Trefftz Plane: CLff, CDff, e\n\
    CONTROL\n     2\n  1.5  flap   \n -2.0  aileron\n\
       2  | # control vars\nflap\naileron\n\
     0.1 0.2 | z' force CL  : CLd*\n";

    #[test]
    fn parses_small_file() {
        let f = parse_mrf(SMALL).unwrap();
        assert_eq!(f.kind, "TOT");
        assert_eq!(f.version, "1.0");
        assert_eq!(f.title, "Demo");
        assert_eq!(f.scalar("# surfaces"), Some(5.0));
        assert_eq!(f.scalar("Cref"), Some(2.0));
        assert_eq!(f.scalar("e"), Some(5.0));
        assert_eq!(f.controls[1], ("aileron".to_string(), -2.0));
        assert_eq!(f.control_names, ["flap", "aileron"]);
        assert_eq!(f.vector("CLd*"), Some(&[0.1, 0.2][..]));
        assert_eq!(f.text, ["Standard axis orientation"]);
    }

    #[test]
    fn reads_three_digit_exponents_without_e() {
        assert_eq!(number("1.500000000000000+300", 1).unwrap(), 1.5e300);
        assert_eq!(number("-2.500000000000000-123", 1).unwrap(), -2.5e-123);
        assert_eq!(number("2.0E+00", 1).unwrap(), 2.0);
        assert!(number("1.5+30", 1).is_err());
        assert!(number("abc", 1).is_err());
        assert!(number("-", 1).is_err());
    }

    #[test]
    fn joins_rows_broken_after_40_values() {
        // ES23.15 of a one-digit value k.
        let row = |k: u32| format!("  {}.000000000000000E+00", k % 9 + 1);
        let first: String = (1..=40).map(row).collect();
        let src = format!(
            "{SMALL}{first}\n{}{}  | y force CY   : CYd*\n",
            row(41),
            row(42)
        );
        let f = parse_mrf(&src).unwrap();
        let want: Vec<f64> = (1..=42).map(|k| f64::from(k % 9 + 1)).collect();
        assert_eq!(f.vector("CYd*"), Some(&want[..]));
        // A broken row without its label is an error, at the end of the
        // file and before a text line.
        let dangling = format!("{SMALL}{first}\n");
        assert!(parse_mrf(&dangling).unwrap_err().0.contains("ended inside"));
        let before_text = format!("{SMALL}{first}\nSome text\n");
        assert!(
            parse_mrf(&before_text)
                .unwrap_err()
                .0
                .contains("without its label")
        );
    }

    #[test]
    fn rejects_count_mismatch() {
        let bad = "TOT\nVERSION 1.0\nx\ny\n 1.0 2.0 | A, B, C\n";
        let e = parse_mrf(bad).unwrap_err();
        assert!(e.0.contains("line 5"), "{e}");
    }

    #[test]
    fn rejects_bad_number() {
        let bad = "TOT\nVERSION 1.0\nx\ny\n 1.0 zz | A, B\n";
        assert!(parse_mrf(bad).is_err());
    }

    #[test]
    fn parses_eig() {
        let e = parse_eig("# t\n#\n  1  -0.5  2.0  \n  2  0.17E-01  0.0\n").unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e[1].run_case, 2);
        assert_eq!(e[1].re, 0.017);
    }
}
