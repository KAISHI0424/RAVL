//! Writer for `.mass` files (VOLAR's own: AVL 3.52 only reads them).
//!
//! The text reads back through [`parse_mass`](super::parse_mass), and so through
//! AVL's `MASGET`, to the same units, gravity, density and rows. To make sure
//! of that, the writer refuses what AVL could not read back the same way.

use std::fmt;
use std::path::Path;

use super::{MASS_COLUMNS, MassFile, MassItem, Quantity, ROW_LIMIT, names_parameter};

/// Names of the table columns, as in AVL's sample files.
const COLUMN_NAMES: [&str; MASS_COLUMNS] = [
    "mass", "x", "y", "z", "Ixx", "Iyy", "Izz", "Ixy", "Ixz", "Iyz",
];

/// Why a [`MassFile`] cannot be written so that AVL reads it back unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    /// What is wrong, naming the value or row.
    pub message: String,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for WriteError {}

impl MassFile {
    /// The file as `.mass` text: the five parameter lines, then one table row
    /// per item with its label as a `!` comment.
    ///
    /// Numbers are written in the shortest form that reads back to the same
    /// `f64` (negative zero is written as `0`). The rows are aligned in columns
    /// when that fits in the 128 columns AVL reads, and single-spaced otherwise.
    /// [`warnings`](MassFile::warnings) and the items' line numbers are not
    /// written.
    ///
    /// # Errors
    ///
    /// A value that is not finite, a unit name or label with a line break or
    /// with blanks at either end (AVL drops them), a unit name longer than
    /// AVL's 32 bytes (in UTF-8), an empty label, a label whose
    /// `=` would make AVL read the row as a parameter line, and a row whose
    /// numbers need more than 128 columns.
    pub fn write(&self) -> Result<String, WriteError> {
        let mut out = String::from("# Mass file written by VOLAR\n#\n");
        let params = [
            ("Lunit", &self.length_unit),
            ("Munit", &self.mass_unit),
            ("Tunit", &self.time_unit),
            ("g", &self.gravity),
            ("rho", &self.density),
        ];
        for (name, q) in params {
            out.push_str(&parameter_line(name, q)?);
            out.push('\n');
        }

        let rows: Vec<[String; MASS_COLUMNS]> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| row_numbers(i, item))
            .collect::<Result<_, _>>()?;
        // The first column is at least one wider than its name, so the header
        // reads `# mass` after the `#` that takes the rows' leading blank.
        let widths: [usize; MASS_COLUMNS] = std::array::from_fn(|k| {
            rows.iter()
                .map(|r| r[k].len())
                .chain([COLUMN_NAMES[k].len() + usize::from(k == 0)])
                .max()
                .unwrap_or(0)
        });

        out.push_str("#\n#");
        out.push_str(&aligned(&COLUMN_NAMES.map(String::from), &widths)[1..]);
        out.push('\n');
        for (i, (item, numbers)) in self.items.iter().zip(&rows).enumerate() {
            let mut line = aligned(numbers, &widths);
            if line.len() > ROW_LIMIT {
                line = numbers.join(" ");
            }
            if line.len() > ROW_LIMIT {
                return Err(row_error(
                    i,
                    item,
                    &format!(
                        "its numbers need {} characters, but AVL reads only {ROW_LIMIT}",
                        line.len()
                    ),
                ));
            }
            if let Some(label) = &item.label {
                check_text(label, "the label").map_err(|e| row_error(i, item, &e))?;
                line.push_str("  ! ");
                line.push_str(label);
                if let Some(eq) = line.find('=')
                    && names_parameter(&line[..eq])
                {
                    return Err(row_error(
                        i,
                        item,
                        &format!(
                            "the '=' in its label '{label}' would make AVL read the row as a \
                             parameter line"
                        ),
                    ));
                }
            }
            out.push_str(&line);
            out.push('\n');
        }
        Ok(out)
    }
}

/// Write `file` to `path` as `.mass` text (see [`MassFile::write`]).
///
/// # Errors
///
/// An I/O error, or [`std::io::ErrorKind::InvalidData`] wrapping a
/// [`WriteError`].
pub fn write_mass_file(path: &Path, file: &MassFile) -> std::io::Result<()> {
    let text = file
        .write()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, text)
}

/// The shortest text that reads back to `x`: plain or exponent form, whichever
/// is shorter (plain on a tie). Zero of either sign is `0`.
fn number(x: f64) -> String {
    if x == 0.0 {
        return "0".to_string();
    }
    let plain = format!("{x}");
    let exp = format!("{x:e}");
    if exp.len() < plain.len() { exp } else { plain }
}

fn parameter_line(name: &str, q: &Quantity) -> Result<String, WriteError> {
    if !q.value.is_finite() {
        return Err(WriteError {
            message: format!("{name} is not a finite number: {}", q.value),
        });
    }
    check_unit(&q.unit).map_err(|reason| WriteError {
        message: format!("the {name} unit name {reason}"),
    })?;
    let mut line = format!("{name:<5} = {}", number(q.value));
    if !q.unit.is_empty() {
        line.push(' ');
        line.push_str(&q.unit);
    }
    Ok(line)
}

fn row_numbers(i: usize, item: &MassItem) -> Result<[String; MASS_COLUMNS], WriteError> {
    let values = item.values();
    for (k, v) in values.iter().enumerate() {
        if !v.is_finite() {
            return Err(row_error(
                i,
                item,
                &format!("{} is not a finite number: {v}", COLUMN_NAMES[k]),
            ));
        }
    }
    Ok(values.map(number))
}

/// The fields right-aligned in their columns, each after two blanks.
fn aligned(fields: &[String; MASS_COLUMNS], widths: &[usize; MASS_COLUMNS]) -> String {
    let mut line = String::new();
    for (field, &w) in fields.iter().zip(widths) {
        line.push_str(&format!("  {field:>w$}"));
    }
    line[1..].to_string()
}

fn row_error(i: usize, item: &MassItem, reason: &str) -> WriteError {
    WriteError {
        message: format!("row {} (line {}): {reason}", i + 1, item.line),
    }
}

/// A unit name reads back unchanged if it has no line break, no blanks at
/// either end (the reader trims blanks) and at most AVL's 32 bytes (the
/// reader cuts it there, as AVL's `CHARACTER*32` does).
fn check_unit(unit: &str) -> Result<(), String> {
    if unit.contains(['\n', '\r']) {
        return Err("has a line break".to_string());
    }
    if unit.trim_matches(' ') != unit {
        return Err(format!("'{unit}' has blanks at an end, which AVL drops"));
    }
    if unit.len() > super::UNIT_LENGTH {
        return Err(format!(
            "'{unit}' is {} bytes long, but AVL keeps only {}",
            unit.len(),
            super::UNIT_LENGTH
        ));
    }
    Ok(())
}

/// A label reads back unchanged if it is not empty and has no line break and no
/// white space at either end (the reader trims it).
fn check_text(label: &str, what: &str) -> Result<(), String> {
    if label.contains(['\n', '\r']) {
        return Err(format!("{what} has a line break"));
    }
    if label.is_empty() || label.trim() != label {
        return Err(format!(
            "{what} '{label}' is empty or has blanks at an end, which AVL drops"
        ));
    }
    Ok(())
}

impl MassItem {
    /// The ten table values: mass, x, y, z, Ixx, Iyy, Izz, Ixy, Ixz, Iyz.
    pub fn values(&self) -> [f64; MASS_COLUMNS] {
        let [x, y, z] = self.xyz;
        let [a, b, c, d, e, f] = self.inertia;
        [self.mass, x, y, z, a, b, c, d, e, f]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mass::parse_mass;

    fn item(values: [f64; MASS_COLUMNS], label: Option<&str>) -> MassItem {
        MassItem {
            line: 7,
            label: label.map(String::from),
            mass: values[0],
            xyz: [values[1], values[2], values[3]],
            inertia: [
                values[4], values[5], values[6], values[7], values[8], values[9],
            ],
        }
    }

    fn file(items: Vec<MassItem>) -> MassFile {
        MassFile {
            items,
            ..MassFile::default()
        }
    }

    fn err(f: &MassFile) -> String {
        f.write().unwrap_err().message
    }

    #[test]
    fn exact_text_of_a_small_file() {
        let f = parse_mass(
            "Lunit = 0.0254 m\n\
             Munit = 0.001 kg\n\
             Tunit = 1.0 s\n\
             g = 9.81\n\
             rho = 1.225 kg/m^3\n\
             1.5  2 0 -0.25 ! wing\n\
             * 1 1 1 1 3\n\
             0.001 1e-7 0 0 1 2 3 0 0 -4\n",
        );
        assert!(f.warnings.is_empty());
        assert_eq!(
            f.write().unwrap(),
            "# Mass file written by VOLAR\n\
             #\n\
             Lunit = 0.0254 m\n\
             Munit = 1e-3 kg\n\
             Tunit = 1 s\n\
             g     = 9.81\n\
             rho   = 1.225 kg/m^3\n\
             #\n\
             # mass     x  y      z  Ixx  Iyy  Izz  Ixy  Ixz  Iyz\n   \
             1.5     2  0  -0.25    0    0    0    0    0    0  ! wing\n  \
             1e-3  1e-7  0      0    3    2    3    0    0   -4\n"
        );
    }

    #[test]
    fn empty_file_writes_the_defaults() {
        let text = MassFile::default().write().unwrap();
        assert_eq!(
            text,
            "# Mass file written by VOLAR\n#\n\
             Lunit = 1 Lunit\n\
             Munit = 1 Munit\n\
             Tunit = 1 Tunit\n\
             g     = 1 Lunit/Tunit^2\n\
             rho   = 1 Munit/Lunit^3\n\
             #\n\
             # mass  x  y  z  Ixx  Iyy  Izz  Ixy  Ixz  Iyz\n"
        );
        assert_eq!(parse_mass(&text), MassFile::default());
    }

    #[test]
    fn empty_unit_names_write_no_trailing_blank() {
        let mut f = MassFile::default();
        f.gravity.unit.clear();
        let text = f.write().unwrap();
        assert!(text.contains("\ng     = 1\n"), "{text}");
        assert_eq!(parse_mass(&text).gravity.unit, "");
    }

    #[test]
    fn numbers_use_the_shortest_exact_form() {
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.0), "1");
        assert_eq!(number(-2.5), "-2.5");
        assert_eq!(number(125000.0), "125000"); // 6 characters either way: plain
        assert_eq!(number(1e7), "1e7");
        assert_eq!(number(0.001), "1e-3");
        assert_eq!(number(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(number(f64::MAX), "1.7976931348623157e308");
        assert_eq!(number(f64::MIN_POSITIVE), "2.2250738585072014e-308");
        assert_eq!(number(5e-324), "5e-324");
        for x in [
            0.1 + 0.2,
            f64::MAX,
            -f64::MIN_POSITIVE,
            5e-324,
            1e21,
            123.456,
        ] {
            assert_eq!(number(x).parse::<f64>().unwrap().to_bits(), x.to_bits());
        }
    }

    #[test]
    fn negative_zero_reads_back_as_zero() {
        let f = file(vec![item([-0.0; MASS_COLUMNS], None)]);
        let back = parse_mass(&f.write().unwrap());
        assert_eq!(
            back.items[0].values().map(f64::to_bits),
            [0.0f64.to_bits(); MASS_COLUMNS]
        );
    }

    #[test]
    fn long_rows_fall_back_to_single_blanks() {
        // Aligned, these rows need more than 128 columns; single-spaced they fit.
        let long = 0.1 + 0.2; // 19 characters
        let a = item(
            [long, long, long, long, long, 1.0, 2.0, 3.0, 4.0, 5.0],
            None,
        );
        let b = item(
            [1.0, 2.0, 3.0, 4.0, 5.0, long, long, long, long, long],
            None,
        );
        let f = file(vec![a, b]);
        let text = f.write().unwrap();
        let rows: Vec<&str> = text.lines().skip(9).collect();
        assert_eq!(
            rows,
            [
                "0.30000000000000004 0.30000000000000004 0.30000000000000004 \
                 0.30000000000000004 0.30000000000000004 1 2 3 4 5",
                "1 2 3 4 5 0.30000000000000004 0.30000000000000004 \
                 0.30000000000000004 0.30000000000000004 0.30000000000000004",
            ]
        );
        let back = parse_mass(&text);
        assert!(back.warnings.is_empty());
        assert_eq!(back.items[0].values(), f.items[0].values());
        assert_eq!(back.items[1].values(), f.items[1].values());
    }

    #[test]
    fn a_row_longer_than_avl_reads_is_an_error() {
        let long = -2.2250738585072014e-308; // 24 characters
        let mut f = file(vec![item([1.0; MASS_COLUMNS], None)]);
        f.items.push(item([long; MASS_COLUMNS], Some("x")));
        f.items[1].line = 12;
        assert_eq!(
            err(&f),
            "row 2 (line 12): its numbers need 249 characters, but AVL reads only 128"
        );
        // Exactly 128 single-spaced characters is fine.
        let v = 0.30000000000000004; // 19 characters: 6 * 19 + 2 + 3 * 1 + 9 = 128
        let mut row = [1.0; MASS_COLUMNS];
        row[..6].fill(v);
        row[6] = 10.0;
        let f = file(vec![item(row, None)]);
        let text = f.write().unwrap();
        assert_eq!(text.lines().last().unwrap().len(), 128);
        assert_eq!(parse_mass(&text).items[0].values(), row);
        // One more character is not.
        row[7] = 10.0;
        assert_eq!(
            err(&file(vec![item(row, None)])),
            "row 1 (line 7): its numbers need 129 characters, but AVL reads only 128"
        );
    }

    #[test]
    fn values_that_are_not_finite_are_errors() {
        for (k, name) in COLUMN_NAMES.iter().enumerate() {
            let mut v = [1.0; MASS_COLUMNS];
            v[k] = f64::NAN;
            assert_eq!(
                err(&file(vec![item([1.0; MASS_COLUMNS], None), item(v, None)])),
                format!("row 2 (line 7): {name} is not a finite number: NaN")
            );
        }
        let mut f = MassFile::default();
        f.density.value = f64::INFINITY;
        assert_eq!(err(&f), "rho is not a finite number: inf");
        let mut f = MassFile::default();
        f.length_unit.value = f64::NEG_INFINITY;
        assert_eq!(err(&f), "Lunit is not a finite number: -inf");
    }

    #[test]
    fn unit_names_must_read_back_unchanged() {
        let mut f = MassFile::default();
        f.mass_unit.unit = "kg\nx".into();
        assert_eq!(err(&f), "the Munit unit name has a line break");
        f.mass_unit.unit = "kg\r".into();
        assert_eq!(err(&f), "the Munit unit name has a line break");
        // T291: AVL keeps 32 bytes of a unit name.
        f.mass_unit.unit = "k".repeat(32);
        let back = crate::mass::parse_mass(&f.write().unwrap());
        assert_eq!(back.mass_unit.unit, "k".repeat(32));
        f.mass_unit.unit = "k".repeat(33);
        assert_eq!(
            err(&f),
            format!(
                "the Munit unit name '{}' is 33 bytes long, but AVL keeps only 32",
                "k".repeat(33)
            )
        );
        // 16 two-byte characters fit; a 17th crosses byte 32.
        f.mass_unit.unit = "\u{e9}".repeat(16);
        let back = crate::mass::parse_mass(&f.write().unwrap());
        assert_eq!(back.mass_unit.unit, "\u{e9}".repeat(16));
        f.mass_unit.unit = format!("k{}", "\u{e9}".repeat(16));
        assert_eq!(
            err(&f),
            format!(
                "the Munit unit name 'k{}' is 33 bytes long, but AVL keeps only 32",
                "\u{e9}".repeat(16)
            )
        );
        f.mass_unit.unit = " kg".into();
        assert_eq!(
            err(&f),
            "the Munit unit name ' kg' has blanks at an end, which AVL drops"
        );
        f.mass_unit.unit = "kg ".into();
        assert_eq!(
            err(&f),
            "the Munit unit name 'kg ' has blanks at an end, which AVL drops"
        );
        // Blanks inside, '=', '!' and '#' are kept: AVL reads the rest of the line.
        f.mass_unit.unit = "lb = 0.4536 kg ! # x".into();
        let back = parse_mass(&f.write().unwrap());
        assert_eq!(back.mass_unit, f.mass_unit);
        assert!(back.warnings.is_empty());
    }

    #[test]
    fn labels_must_read_back_unchanged() {
        let one = [1.0; MASS_COLUMNS];
        for (label, reason) in [
            (
                "",
                "the label '' is empty or has blanks at an end, which AVL drops",
            ),
            (
                " wing",
                "the label ' wing' is empty or has blanks at an end, which AVL drops",
            ),
            (
                "wing\t",
                "the label 'wing\t' is empty or has blanks at an end, which AVL drops",
            ),
            ("a\nb", "the label has a line break"),
            (
                "flag=1",
                "the '=' in its label 'flag=1' would make AVL read the row as a parameter line",
            ),
            (
                "rho=x",
                "the '=' in its label 'rho=x' would make AVL read the row as a parameter line",
            ),
            (
                "my Lunit = 2",
                "the '=' in its label 'my Lunit = 2' would make AVL read the row as a parameter \
                 line",
            ),
        ] {
            assert_eq!(
                err(&file(vec![item(one, Some(label))])),
                format!("row 1 (line 7): {reason}"),
                "{label:?}"
            );
        }
        // An '=' with no parameter name before it is fine, as are '!' and '#'.
        for label in ["tail=1", "x = y", "a!b", "#3", "fin = rudder + tab", "g"] {
            let f = file(vec![item(one, Some(label))]);
            let back = parse_mass(&f.write().unwrap());
            assert!(back.warnings.is_empty(), "{label}");
            assert_eq!(back.items[0].label.as_deref(), Some(label));
        }
    }

    #[test]
    fn names_parameter_agrees_with_the_reader() {
        for key in [
            "",
            "x",
            "Lunit",
            "lunit",
            "Munit ",
            " Tunit",
            "g",
            "G",
            "rho",
            "RHO",
            "mass",
            "length",
            "1 2 3 ! wing",
            "1 2 3 ! tail",
            "Lunitg",
        ] {
            let mut f = MassFile::default();
            assert_eq!(
                names_parameter(key),
                super::super::parameter(&mut f, key).is_some(),
                "{key:?}"
            );
        }
    }

    #[test]
    fn write_mass_file_reports_bad_data_as_invalid_data() {
        let dir = std::env::temp_dir().join(format!("volar-mass-write-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ok.mass");
        let f = file(vec![item([2.0; MASS_COLUMNS], Some("ballast"))]);
        write_mass_file(&path, &f).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), f.write().unwrap());
        let mut bad = f.clone();
        bad.gravity.value = f64::NAN;
        let e = write_mass_file(&dir.join("bad.mass"), &bad).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(e.to_string(), "g is not a finite number: NaN");
        assert!(!dir.join("bad.mass").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
