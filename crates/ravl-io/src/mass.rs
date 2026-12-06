//! Reader for AVL mass files (`.mass`): units, gravity, air density and the mass
//! and inertia table.
//!
//! Reads files exactly as AVL's `MASGET` does, so RAVL gets the same totals:
//!
//! - A line whose **first column** is `#` or `!` is a comment.
//! - A line starting with `*` sets multipliers, and a line starting with `+` sets
//!   adders, for the table columns that follow. Each changes only the columns it
//!   gives and lasts until the next `*` or `+` line. AVL reads them from columns
//!   2 to 80 only.
//! - A line with an `=` after its first column, whose text before the `=`
//!   contains `Lunit`, `Munit`, `Tunit`, `g` or `rho` (checked in that order,
//!   case-sensitive), sets that value. The first word after the `=` is the number
//!   and the rest of the line is the unit name.
//! - Every other line is a table row: mass, x, y, z, Ixx, Iyy, Izz, Ixy, Ixz, Iyz.
//!   Missing values are 0, values after the tenth are ignored, and text after `!`
//!   is a comment (RAVL keeps it as the row's label). AVL reads only the first 128
//!   columns; RAVL does the same and warns when it drops text.
//! - A line AVL cannot read is skipped with a warning, as AVL does.
//!
//! AVL's quirks are kept on purpose: a blank or comment-only line is a row of
//! zeros, so it adds the current adders (RAVL keeps such a row only when it
//! changes the totals); a number with a `+` sign in column 1 makes the line an
//! adder line; and `g` matches any text with a lowercase `g` before an `=`.

use std::path::Path;

use crate::Warning;
use crate::lexer::{Line, parse_numbers};

mod properties;
mod write;
pub use properties::{DerivedUnits, MassProperties};
pub use write::{WriteError, write_mass_file};

/// Number of columns in the mass table (and in `*` and `+` lines).
pub const MASS_COLUMNS: usize = 10;

/// AVL's `GETFLT` reads only this many characters of a table row.
const ROW_LIMIT: usize = 128;

/// AVL reads `*` and `+` lines from column 2 to this column.
const FACTOR_LIMIT: usize = 80;

/// A value and its unit name, such as `Lunit = 0.3048 m`.
#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    /// The number.
    pub value: f64,
    /// The unit name: the rest of the line after the number, with blanks trimmed.
    pub unit: String,
}

impl Quantity {
    fn new(value: f64, unit: &str) -> Self {
        Self {
            value,
            unit: unit.to_string(),
        }
    }
}

/// One row of the mass table, after the `*` multipliers and `+` adders are applied.
#[derive(Debug, Clone, PartialEq)]
pub struct MassItem {
    /// 1-based line number in the file.
    pub line: usize,
    /// The comment after `!` on the row, if any (for example `wing`).
    pub label: Option<String>,
    /// Mass, in `Munit`.
    pub mass: f64,
    /// Location of the item's own CG, in `Lunit`, in the `.avl` file's axes.
    pub xyz: [f64; 3],
    /// Ixx, Iyy, Izz, Ixy, Ixz, Iyz about the item's own CG, in `Munit Lunit^2`.
    pub inertia: [f64; 6],
}

/// The contents of a `.mass` file, as AVL reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct MassFile {
    /// `Lunit`: the length unit of the table and of the `.avl` file. Default 1 `Lunit`.
    pub length_unit: Quantity,
    /// `Munit`: the mass unit of the table. Default 1 `Munit`.
    pub mass_unit: Quantity,
    /// `Tunit`: the time unit. Default 1 `Tunit`.
    pub time_unit: Quantity,
    /// `g`: gravity, the default for trim. Default 1 `Lunit/Tunit^2`.
    pub gravity: Quantity,
    /// `rho`: air density, the default for trim. Default 1 `Munit/Lunit^3`.
    pub density: Quantity,
    /// The table rows, in file order.
    pub items: Vec<MassItem>,
    /// Lines AVL skips, and text it drops, with the reason.
    pub warnings: Vec<Warning>,
}

impl Default for MassFile {
    /// AVL's values when a file sets nothing.
    fn default() -> Self {
        Self {
            length_unit: Quantity::new(1.0, "Lunit"),
            mass_unit: Quantity::new(1.0, "Munit"),
            time_unit: Quantity::new(1.0, "Tunit"),
            gravity: Quantity::new(1.0, "Lunit/Tunit^2"),
            density: Quantity::new(1.0, "Munit/Lunit^3"),
            items: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

/// Parse the text of a `.mass` file. Never fails: like AVL, it skips the lines it
/// cannot read and lists them in [`MassFile::warnings`].
// Ported from AVL 3.52 amass.f: MASGET (reading the file)
pub fn parse_mass(text: &str) -> MassFile {
    let mut file = MassFile::default();
    let mut fac = [1.0; MASS_COLUMNS];
    let mut add = [0.0; MASS_COLUMNS];

    for (i, raw) in text.lines().enumerate() {
        let number = i + 1;
        match raw.chars().next() {
            Some('#' | '!') => continue,
            Some(c @ ('*' | '+')) => {
                let line = Line {
                    number,
                    text: columns(raw, 1, FACTOR_LIMIT),
                    column: 2,
                };
                match line.getflt(MASS_COLUMNS) {
                    Ok(v) => {
                        let target = if c == '*' { &mut fac } else { &mut add };
                        target[..v.len()].copy_from_slice(&v);
                    }
                    Err(e) => file.warnings.push(bad_line(number, &e.message)),
                }
                continue;
            }
            _ => {}
        }

        if let Some(eq) = raw.find('=').filter(|&eq| eq > 0)
            && let Some(slot) = parameter(&mut file, &raw[..eq])
        {
            match quantity(&raw[eq + 1..]) {
                Ok(q) => *slot = q,
                Err(reason) => file.warnings.push(bad_line(number, &reason)),
            }
            continue;
        }

        let text = columns(raw, 0, ROW_LIMIT);
        if dropped_text(raw, text) {
            file.warnings.push(Warning {
                line: number,
                message: format!("text after column {ROW_LIMIT} is ignored, as in AVL"),
            });
        }
        let line = Line {
            number,
            text,
            column: 1,
        };
        match line.getflt(MASS_COLUMNS) {
            Ok(v) => {
                let mut r = [0.0; MASS_COLUMNS];
                r[..v.len()].copy_from_slice(&v);
                let val: [f64; MASS_COLUMNS] = std::array::from_fn(|k| fac[k] * r[k] + add[k]);
                let adds_nothing = val[0] == 0.0 && val[4..].iter().all(|&x| x == 0.0);
                if v.is_empty() && adds_nothing {
                    // A blank or comment-only line: a zero row that changes no total.
                    continue;
                }
                file.items.push(MassItem {
                    line: number,
                    label: label(raw),
                    mass: val[0],
                    xyz: [val[1], val[2], val[3]],
                    inertia: [val[4], val[5], val[6], val[7], val[8], val[9]],
                });
            }
            Err(e) => file.warnings.push(bad_line(number, &e.message)),
        }
    }
    file
}

/// Read and parse a `.mass` file.
pub fn read_mass_file(path: &Path) -> std::io::Result<MassFile> {
    Ok(parse_mass(&std::fs::read_to_string(path)?))
}

/// The value a `name = value unit` line sets, matched like AVL: the first of
/// `Lunit`, `Munit`, `Tunit`, `g`, `rho` that appears anywhere in `key`.
fn parameter<'a>(file: &'a mut MassFile, key: &str) -> Option<&'a mut Quantity> {
    if key.contains("Lunit") {
        Some(&mut file.length_unit)
    } else if key.contains("Munit") {
        Some(&mut file.mass_unit)
    } else if key.contains("Tunit") {
        Some(&mut file.time_unit)
    } else if key.contains('g') {
        Some(&mut file.gravity)
    } else if key.contains("rho") {
        Some(&mut file.density)
    } else {
        None
    }
}

/// True if AVL reads a line whose text before the `=` is `key` as a parameter
/// line (see [`parameter`]).
fn names_parameter(key: &str) -> bool {
    ["Lunit", "Munit", "Tunit", "g", "rho"]
        .iter()
        .any(|n| key.contains(n))
}

/// Parse the text after `=`: the first blank-delimited word is the number (read
/// like a Fortran list-directed `READ`), the rest is the unit name.
fn quantity(rest: &str) -> Result<Quantity, String> {
    let rest = rest.trim_start_matches(' ');
    let (word, unit) = rest.split_once(' ').unwrap_or((rest, ""));
    let value = parse_numbers(word, 0, 0)
        .ok()
        .and_then(|v| v.first().copied())
        .ok_or_else(|| format!("expected a number after '=', found '{word}'"))?;
    Ok(Quantity::new(value, unit.trim_matches(' ')))
}

/// Characters `from..to` (0-based, by character) of `raw`, like Fortran's
/// `LINE(from+1:to)`.
fn columns(raw: &str, from: usize, to: usize) -> &str {
    let byte = |n: usize| raw.char_indices().nth(n).map_or(raw.len(), |(b, _)| b);
    &raw[byte(from)..byte(to)]
}

/// True if AVL's column limit cut off anything but blanks or a comment.
fn dropped_text(raw: &str, kept: &str) -> bool {
    if kept.contains('!') {
        return false;
    }
    let rest = &raw[kept.len()..];
    let rest = rest.split('!').next().unwrap_or("");
    !rest.trim().is_empty()
}

/// The comment after the first `!`, trimmed, if it is not empty.
fn label(raw: &str) -> Option<String> {
    let (_, comment) = raw.split_once('!')?;
    let comment = comment.trim();
    (!comment.is_empty()).then(|| comment.to_string())
}

fn bad_line(line: usize, reason: &str) -> Warning {
    Warning {
        line,
        message: format!("bad data line ignored: {reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_has_avl_defaults() {
        let f = parse_mass("");
        assert_eq!(f, MassFile::default());
        assert_eq!(f.length_unit, Quantity::new(1.0, "Lunit"));
        assert_eq!(f.gravity.unit, "Lunit/Tunit^2");
        assert_eq!(f.density.unit, "Munit/Lunit^3");
    }

    #[test]
    fn reads_units_gravity_and_density() {
        let src =
            "Lunit = 0.3048 m\nMunit = 0.4535 kg\nTunit = 1.0    s\n\ng   = 9.81\nrho = 0.38\n";
        let f = parse_mass(src);
        assert_eq!(f.length_unit, Quantity::new(0.3048, "m"));
        assert_eq!(f.mass_unit, Quantity::new(0.4535, "kg"));
        assert_eq!(f.time_unit, Quantity::new(1.0, "s"));
        assert_eq!(f.gravity, Quantity::new(9.81, ""));
        assert_eq!(f.density, Quantity::new(0.38, ""));
        assert!(f.items.is_empty() && f.warnings.is_empty());
    }

    #[test]
    fn unit_name_is_the_rest_of_the_line() {
        let f = parse_mass("rho = 1.225D0   kg / m^3  \n");
        assert_eq!(f.density, Quantity::new(1.225, "kg / m^3"));
    }

    #[test]
    fn keywords_are_found_anywhere_before_the_equals_sign() {
        // AVL searches the text before `=` for `g`, so `wing` sets gravity.
        let f = parse_mass("my Lunit=2 in\nwing = 5\n");
        assert_eq!(f.length_unit, Quantity::new(2.0, "in"));
        assert_eq!(f.gravity.value, 5.0);
        assert!(f.items.is_empty());
    }

    #[test]
    fn reads_table_rows_with_missing_values_as_zero() {
        let f = parse_mass(" 0.1773 0.02463 0.  0.2239   1.350   0.7509  2.095\n");
        assert_eq!(
            f.items,
            [MassItem {
                line: 1,
                label: None,
                mass: 0.1773,
                xyz: [0.02463, 0.0, 0.2239],
                inertia: [1.350, 0.7509, 2.095, 0.0, 0.0, 0.0],
            }]
        );
    }

    #[test]
    fn keeps_the_comment_as_a_label_and_ignores_extra_values() {
        let f = parse_mass("1 2 3 4 5 6 7 8 9 10 11 ! wing  \n");
        let item = &f.items[0];
        assert_eq!(item.label.as_deref(), Some("wing"));
        assert_eq!(item.inertia, [5.0, 6.0, 7.0, 8.0, 9.0, 10.0]);
    }

    #[test]
    fn multipliers_and_adders_apply_to_later_rows() {
        let src = "\
1 1 0 0
* 2 3
1 1 0 0
+ 0 10
1 1 0 0
* 1 1
1 1 0 0
";
        let f = parse_mass(src);
        let got: Vec<(f64, f64)> = f.items.iter().map(|i| (i.mass, i.xyz[0])).collect();
        assert_eq!(got, [(1.0, 1.0), (2.0, 3.0), (2.0, 13.0), (1.0, 11.0)]);
    }

    #[test]
    fn blank_lines_add_the_current_adders_like_avl() {
        // Without adders a blank line adds nothing and is dropped.
        assert!(parse_mass("\n   \n  ! note\n").items.is_empty());
        // With a mass adder, AVL counts each blank line as a row.
        let f = parse_mass("+ 2\n\n1\n");
        let masses: Vec<f64> = f.items.iter().map(|i| i.mass).collect();
        assert_eq!(masses, [2.0, 3.0]);
        assert_eq!(f.items[0].line, 2);
    }

    #[test]
    fn explicit_zero_rows_are_kept() {
        let f = parse_mass("0.0  -8.3  0.0  0.0  0 0 0  ! nose wt.\n");
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].xyz[0], -8.3);
    }

    #[test]
    fn bad_lines_are_skipped_with_a_warning() {
        let src = "Mass 1 2\n* 2 x\n1 1\nfoo = 3\n= 4\n";
        let f = parse_mass(src);
        let lines: Vec<usize> = f.warnings.iter().map(|w| w.line).collect();
        assert_eq!(lines, [1, 2, 4, 5]);
        assert!(f.warnings[0].message.starts_with("bad data line ignored"));
        // The bad `*` line changed no multiplier.
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].mass, 1.0);
    }

    #[test]
    fn bad_parameter_value_is_skipped() {
        let f = parse_mass("g = 9.81m/s2\n");
        assert_eq!(f.gravity, Quantity::new(1.0, "Lunit/Tunit^2"));
        assert_eq!(f.warnings.len(), 1);
    }

    #[test]
    fn indented_hash_is_not_a_comment() {
        let f = parse_mass("  # mass x y z\n");
        assert_eq!(f.warnings.len(), 1);
    }

    #[test]
    fn plus_sign_in_column_one_makes_an_adder_line() {
        let f = parse_mass("+5 1\n1 1\n");
        assert_eq!(f.items.len(), 1);
        assert_eq!(f.items[0].mass, 6.0);
    }

    #[test]
    fn text_past_column_128_is_ignored_with_a_warning() {
        let row = format!("1 2{}9", " ".repeat(130));
        let f = parse_mass(&row);
        assert_eq!(f.items[0].xyz, [2.0, 0.0, 0.0]);
        assert_eq!(f.warnings.len(), 1);
        // A comment past the limit is not worth a warning.
        let row = format!("1 2{}! note", " ".repeat(130));
        assert!(parse_mass(&row).warnings.is_empty());
    }

    #[test]
    fn factor_lines_are_read_to_column_80_only() {
        let line = format!("*{}2", " ".repeat(80));
        let f = parse_mass(&format!("{line}\n1\n"));
        assert_eq!(f.items[0].mass, 1.0);
    }

    #[test]
    fn windows_line_endings_are_fine() {
        let f = parse_mass("Lunit = 1.0 ft\r\n1 2 3 4\r\n");
        assert_eq!(f.length_unit.unit, "ft");
        assert_eq!(f.items[0].xyz, [2.0, 3.0, 4.0]);
    }
}
