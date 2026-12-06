//! Parser for AVL's machine-readable (MRF) output files and `.eig` eigenvalue files.
//!
//! An MRF file starts with four header lines (kind, `VERSION x`, description, title),
//! then data lines of the form `numbers... | label`. The label's names, after the last
//! `:` if there is one, are separated by commas and match the numbers one to one.
//! A label ending in `*` (like `CLd*`) names a vector with one value per control.
//! `CONTROL`/`DESIGN` blocks give a count line, then `value name` lines.
//! `# control vars` / `# design vars` give a count, then one name per line.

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
    tok.parse::<f64>()
        .or_else(|_| err(line, format!("not a number: '{tok}'")))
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
    let mut i = 4;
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
        let Some((nums, label)) = line.split_once('|') else {
            f.text.push(trimmed.to_string());
            continue;
        };
        let values = nums
            .split_whitespace()
            .map(|t| number(t, lineno))
            .collect::<Result<Vec<f64>, _>>()?;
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
