//! Reader and writer for XFOIL's polar save files (`PACC` output), VOLAR's
//! own (not in AVL; improvement plan P1, task T1026).
//!
//! A polar file has a free-text header (XFOIL's version line, `Calculated
//! polar for: <name>`, the Mach / Re / Ncrit line), then a column line
//! (`alpha CL CD CDp CM Top_Xtr Bot_Xtr`, any extra columns allowed), a
//! dashed line, and one row of numbers per point:
//!
//! ```text
//!  Calculated polar for: NACA 0012
//!
//!  Mach =   0.000     Re =     1.000 e 6     Ncrit =   9.000
//!
//!    alpha    CL        CD       CDp       CM     Top_Xtr  Bot_Xtr
//!   ------ -------- --------- --------- -------- -------- --------
//!   -2.000  -0.2142   0.00563   0.00103  -0.0026   0.7914   0.2961
//! ```
//!
//! The reader needs the columns `alpha`, `CL`, `CD` and `CM` (in any
//! case), every row to hold one number per column, and alpha to increase
//! strictly from row to row. Lines starting with `#` are comments and
//! blank lines are skipped anywhere.

use std::fmt;
use volar_math::Portable;

/// The columns every polar must have, in the order the errors name them.
pub const REQUIRED_COLUMNS: [&str; 4] = ["alpha", "CL", "CD", "CM"];

/// One XFOIL polar.
#[derive(Debug, Clone, PartialEq)]
pub struct XfoilPolar {
    /// The text after `Calculated polar for:`, trimmed.
    pub name: Option<String>,
    /// The Mach number of the `Mach =` line.
    pub mach: Option<f64>,
    /// The Reynolds number of the `Re =` line (XFOIL writes it as
    /// `1.000 e 6`).
    pub reynolds: Option<f64>,
    /// The `Ncrit =` value.
    pub ncrit: Option<f64>,
    /// The column names as the file spells them.
    pub columns: Vec<String>,
    /// One row per point, one number per column.
    pub rows: Vec<Vec<f64>>,
}

impl XfoilPolar {
    /// The index of the column named `name` (any case).
    #[must_use]
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))
    }

    /// The values of column `name` (any case), `None` if there is none.
    #[must_use]
    pub fn values(&self, name: &str) -> Option<Vec<f64>> {
        let k = self.column(name)?;
        Some(self.rows.iter().map(|r| r[k]).collect())
    }
}

/// Why a polar file could not be read. Line numbers count from 1.
#[derive(Debug, Clone, PartialEq)]
pub enum PolarError {
    /// No line starts with the column name `alpha`.
    NoTable,
    /// The column line lacks one of [`REQUIRED_COLUMNS`].
    MissingColumn {
        /// The column line.
        line: usize,
        /// The missing column.
        column: &'static str,
    },
    /// The column line has no rows after it.
    NoRows {
        /// The column line.
        line: usize,
    },
    /// A row holds another number of fields than there are columns.
    FieldCount {
        /// The row's line.
        line: usize,
        /// The number of columns.
        expected: usize,
        /// The number of fields on the row.
        found: usize,
    },
    /// A field is not a number.
    BadNumber {
        /// The row's line.
        line: usize,
        /// The column's name as the file spells it.
        column: String,
        /// The field.
        text: String,
    },
    /// Alpha does not increase from the row before.
    AlphaNotIncreasing {
        /// The row's line.
        line: usize,
        /// Its alpha.
        alpha: f64,
        /// The alpha of the row before.
        previous: f64,
    },
}

impl fmt::Display for PolarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTable => {
                f.write_str("no polar table: no line starts with the column name alpha")
            }
            Self::MissingColumn { line, column } => {
                write!(f, "line {line}: the column line has no {column} column")
            }
            Self::NoRows { line } => write!(f, "line {line}: the polar table has no rows"),
            Self::FieldCount {
                line,
                expected,
                found,
            } => write!(f, "line {line}: {found} numbers for {expected} columns"),
            Self::BadNumber { line, column, text } => {
                write!(f, "line {line}: {column} is not a number: {text}")
            }
            Self::AlphaNotIncreasing {
                line,
                alpha,
                previous,
            } => write!(
                f,
                "line {line}: alpha {alpha} does not increase from {previous} on the row before"
            ),
        }
    }
}

impl std::error::Error for PolarError {}

/// The number after `key` on `line` (`Mach =   0.000`), if any.
fn number_after(line: &str, key: &str) -> Option<f64> {
    let rest = &line[line.find(key)? + key.len()..];
    rest.split_whitespace().next()?.parse().ok()
}

/// XFOIL's `Re =     1.000 e 6`: the mantissa, then `e` and the
/// exponent as separate words.
fn reynolds_after(line: &str) -> Option<f64> {
    let rest = &line[line.find("Re =")? + 4..];
    let mut words = rest.split_whitespace();
    let mantissa = words.next()?;
    match (words.next(), words.next()) {
        (Some("e" | "E"), Some(exp)) => format!("{mantissa}e{exp}").parse().ok(),
        _ => mantissa.parse().ok(),
    }
}

fn skipped(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with('#')
}

/// Reads an XFOIL polar file.
///
/// # Errors
/// [`PolarError`], with the line it stopped on.
pub fn read_xfoil_polar(text: &str) -> Result<XfoilPolar, PolarError> {
    let lines: Vec<&str> = text.lines().collect();
    let mut polar = XfoilPolar {
        name: None,
        mach: None,
        reynolds: None,
        ncrit: None,
        columns: Vec::new(),
        rows: Vec::new(),
    };
    let mut header = None;
    for (i, line) in lines.iter().enumerate() {
        if skipped(line) {
            continue;
        }
        if let Some(k) = line.find("Calculated polar for:") {
            let name = line[k + "Calculated polar for:".len()..].trim();
            polar.name = (!name.is_empty()).then(|| name.to_string());
        }
        if line.contains("Mach =") {
            polar.mach = number_after(line, "Mach =");
            polar.reynolds = reynolds_after(line);
            polar.ncrit = number_after(line, "Ncrit =");
        }
        let first = line.split_whitespace().next().unwrap_or("");
        if first.eq_ignore_ascii_case("alpha") {
            header = Some(i);
            break;
        }
    }
    let h = header.ok_or(PolarError::NoTable)?;
    polar.columns = lines[h].split_whitespace().map(str::to_string).collect();
    for column in REQUIRED_COLUMNS {
        if polar.column(column).is_none() {
            return Err(PolarError::MissingColumn {
                line: h + 1,
                column,
            });
        }
    }
    let ka = polar.column("alpha").unwrap_or(0);
    let n = polar.columns.len();
    for (i, line) in lines.iter().enumerate().skip(h + 1) {
        if skipped(line) {
            continue;
        }
        let t = line.trim();
        if polar.rows.is_empty() && t.chars().all(|c| c == '-' || c.is_whitespace()) {
            continue;
        }
        let fields: Vec<&str> = t.split_whitespace().collect();
        if fields.len() != n {
            return Err(PolarError::FieldCount {
                line: i + 1,
                expected: n,
                found: fields.len(),
            });
        }
        let mut row = Vec::with_capacity(n);
        for (field, column) in fields.iter().zip(&polar.columns) {
            let v: f64 = field
                .parse()
                .ok()
                .filter(|v: &f64| v.is_finite())
                .ok_or_else(|| PolarError::BadNumber {
                    line: i + 1,
                    column: column.clone(),
                    text: (*field).to_string(),
                })?;
            row.push(v);
        }
        if let Some(prev) = polar.rows.last()
            && row[ka] <= prev[ka]
        {
            return Err(PolarError::AlphaNotIncreasing {
                line: i + 1,
                alpha: row[ka],
                previous: prev[ka],
            });
        }
        polar.rows.push(row);
    }
    if polar.rows.is_empty() {
        return Err(PolarError::NoRows { line: h + 1 });
    }
    Ok(polar)
}

/// The field width and decimals XFOIL writes a column with (fields
/// follow each other without separators): alpha F8.3, CL and CM F9.4, CD
/// and CDp F10.5, the transition points F9.4, other columns F10.5. A
/// column whose name is longer gets a field one wider than the name.
#[must_use]
pub fn column_format(name: &str) -> (usize, usize) {
    match name.to_ascii_lowercase().as_str() {
        "alpha" => (8, 3),
        "cl" | "cm" | "top_xtr" | "bot_xtr" => (9, 4),
        _ => (10, 5),
    }
}

/// Writes `polar` in XFOIL's layout, each column with
/// [`column_format`]. Reading the text back gives `polar` again when its
/// numbers have no more decimals than their columns print (and the
/// Reynolds number no more than three in its mantissa).
#[must_use]
pub fn write_xfoil_polar(polar: &XfoilPolar) -> String {
    let mut s = String::from("\n       XFOIL         Version 6.99 (written by VOLAR)\n\n");
    if let Some(name) = &polar.name {
        s += &format!(" Calculated polar for: {name}\n\n");
    }
    if polar.mach.is_some() || polar.reynolds.is_some() || polar.ncrit.is_some() {
        let re = polar.reynolds.unwrap_or(0.0);
        let exp = if re == 0.0 {
            0
        } else {
            re.abs().plog10().floor() as i32
        };
        let mantissa = re / 10f64.powi(exp);
        s += &format!(
            " Mach = {:7.3}     Re = {:9.3} e {exp}     Ncrit = {:7.3}\n\n",
            polar.mach.unwrap_or(0.0),
            mantissa,
            polar.ncrit.unwrap_or(0.0)
        );
    }
    let formats: Vec<(usize, usize)> = polar
        .columns
        .iter()
        .map(|c| {
            let (w, d) = column_format(c);
            (w.max(c.len() + 1), d)
        })
        .collect();
    for (c, (w, _)) in polar.columns.iter().zip(&formats) {
        s += &format!("{c:>w$}", w = *w);
    }
    s.push('\n');
    for (c, (w, _)) in polar.columns.iter().zip(&formats) {
        // XFOIL's dashes: 6 under alpha, one fewer than the width elsewhere.
        let n = if c.eq_ignore_ascii_case("alpha") {
            w - 2
        } else {
            w - 1
        };
        s += &format!("{:>w$}", "-".repeat(n), w = *w);
    }
    s.push('\n');
    for row in &polar.rows {
        for (v, (w, d)) in row.iter().zip(&formats) {
            let field = format!("{v:>w$.d$}", w = *w, d = *d);
            // A number wider than its field keeps one blank before it.
            if !field.starts_with(' ') {
                s.push(' ');
            }
            s += &field;
        }
        s.push('\n');
    }
    s
}

/// The columns of a polar CSV file (any case, any order; other columns
/// are ignored).
pub const CSV_COLUMNS: [&str; 6] = ["re", "mach", "alpha", "cl", "cd", "cm"];

/// One polar of a CSV file: the rows of one Reynolds and Mach number.
#[derive(Debug, Clone, PartialEq)]
pub struct PolarSet {
    /// Reynolds number.
    pub reynolds: f64,
    /// Mach number.
    pub mach: f64,
    /// Angles of attack, strictly increasing.
    pub alpha: Vec<f64>,
    /// Lift coefficients.
    pub cl: Vec<f64>,
    /// Drag coefficients.
    pub cd: Vec<f64>,
    /// Moment coefficients.
    pub cm: Vec<f64>,
}

/// Why a polar CSV file could not be read. Line numbers count from 1.
#[derive(Debug, Clone, PartialEq)]
pub enum PolarCsvError {
    /// No line other than comments and blanks.
    Empty,
    /// The header lacks one of [`CSV_COLUMNS`].
    MissingColumn {
        /// The header's line.
        line: usize,
        /// The missing column.
        column: &'static str,
    },
    /// The same column twice in the header.
    DuplicateColumn {
        /// The header's line.
        line: usize,
        /// The column, as the header spells it the second time.
        column: String,
    },
    /// No row after the header.
    NoRows,
    /// A row with another number of fields than the header.
    FieldCount {
        /// The row's line.
        line: usize,
        /// The header's number of fields.
        expected: usize,
        /// The row's.
        found: usize,
    },
    /// A field of a polar column is not a finite number.
    BadNumber {
        /// The row's line.
        line: usize,
        /// The column, as the header spells it.
        column: String,
        /// The field.
        text: String,
    },
    /// Alpha does not increase from the previous row of the same Reynolds
    /// and Mach number.
    AlphaNotIncreasing {
        /// The row's line.
        line: usize,
        /// Its alpha.
        alpha: f64,
        /// The alpha of the previous row of its polar.
        previous: f64,
        /// The polar's Reynolds number.
        reynolds: f64,
        /// The polar's Mach number.
        mach: f64,
    },
}

impl fmt::Display for PolarCsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty polar file: no header line"),
            Self::MissingColumn { line, column } => {
                write!(f, "line {line}: the header has no {column} column")
            }
            Self::DuplicateColumn { line, column } => {
                write!(f, "line {line}: the header names {column} twice")
            }
            Self::NoRows => f.write_str("the polar file has no rows after its header"),
            Self::FieldCount {
                line,
                expected,
                found,
            } => write!(f, "line {line}: {found} fields for {expected} columns"),
            Self::BadNumber { line, column, text } => {
                write!(f, "line {line}: {column} is not a number: {text}")
            }
            Self::AlphaNotIncreasing {
                line,
                alpha,
                previous,
                reynolds,
                mach,
            } => write!(
                f,
                "line {line}: alpha {alpha} does not increase from {previous} \
                 (Re {reynolds}, Mach {mach})"
            ),
        }
    }
}

impl std::error::Error for PolarCsvError {}

/// Reads a polar CSV file: a header naming [`CSV_COLUMNS`], then one row
/// per point; rows of the same Reynolds and Mach number form one
/// [`PolarSet`] (in the order their first rows appear), their alphas
/// increasing in file order. Fields are separated by commas and trimmed;
/// lines starting with `#` and blank lines are skipped.
///
/// # Errors
/// [`PolarCsvError`], with the line it stopped on.
pub fn read_polar_csv(text: &str) -> Result<Vec<PolarSet>, PolarCsvError> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !skipped(l))
        .map(|(i, l)| (i + 1, l));
    let (hline, header) = lines.next().ok_or(PolarCsvError::Empty)?;
    let names: Vec<&str> = header.split(',').map(str::trim).collect();
    for (k, name) in names.iter().enumerate() {
        if names[..k].iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(PolarCsvError::DuplicateColumn {
                line: hline,
                column: (*name).to_string(),
            });
        }
    }
    let mut index = [0usize; 6];
    for (slot, column) in index.iter_mut().zip(CSV_COLUMNS) {
        *slot = names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(column))
            .ok_or(PolarCsvError::MissingColumn {
                line: hline,
                column,
            })?;
    }
    let mut sets: Vec<PolarSet> = Vec::new();
    for (line, l) in lines {
        let fields: Vec<&str> = l.split(',').map(str::trim).collect();
        if fields.len() != names.len() {
            return Err(PolarCsvError::FieldCount {
                line,
                expected: names.len(),
                found: fields.len(),
            });
        }
        let mut v = [0.0; 6];
        for (x, &k) in v.iter_mut().zip(&index) {
            *x = fields[k]
                .parse()
                .ok()
                .filter(|x: &f64| x.is_finite())
                .ok_or_else(|| PolarCsvError::BadNumber {
                    line,
                    column: names[k].to_string(),
                    text: fields[k].to_string(),
                })?;
        }
        let [re, mach, alpha, cl, cd, cm] = v;
        let set = match sets.iter().position(|s| s.reynolds == re && s.mach == mach) {
            Some(k) => &mut sets[k],
            None => {
                sets.push(PolarSet {
                    reynolds: re,
                    mach,
                    alpha: Vec::new(),
                    cl: Vec::new(),
                    cd: Vec::new(),
                    cm: Vec::new(),
                });
                sets.last_mut().expect("just pushed")
            }
        };
        if let Some(&previous) = set.alpha.last()
            && alpha <= previous
        {
            return Err(PolarCsvError::AlphaNotIncreasing {
                line,
                alpha,
                previous,
                reynolds: re,
                mach,
            });
        }
        set.alpha.push(alpha);
        set.cl.push(cl);
        set.cd.push(cd);
        set.cm.push(cm);
    }
    if sets.is_empty() {
        return Err(PolarCsvError::NoRows);
    }
    Ok(sets)
}

/// Writes polar sets as CSV (`re,mach,alpha,cl,cd,cm`), every number in
/// Rust's shortest form that reads back to the same value, so
/// [`read_polar_csv`] gives the sets back exactly (for sets of distinct
/// Reynolds and Mach numbers, each with increasing alpha).
#[must_use]
pub fn write_polar_csv(sets: &[PolarSet]) -> String {
    let mut s = String::from("re,mach,alpha,cl,cd,cm\n");
    for p in sets {
        for k in 0..p.alpha.len() {
            s += &format!(
                "{},{},{},{},{},{}\n",
                p.reynolds, p.mach, p.alpha[k], p.cl[k], p.cd[k], p.cm[k]
            );
        }
    }
    s
}

/// CL, CD and CM at one angle of attack, from [`XfoilPolar::at_alpha`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarPoint {
    /// Lift coefficient.
    pub cl: f64,
    /// Drag coefficient.
    pub cd: f64,
    /// Moment coefficient.
    pub cm: f64,
}

/// An angle of attack outside a polar's rows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutsidePolar {
    /// The angle asked for.
    pub alpha: f64,
    /// The polar's first alpha.
    pub first: f64,
    /// Its last alpha.
    pub last: f64,
}

impl fmt::Display for OutsidePolar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "alpha {} is outside the polar's range {} to {}",
            self.alpha, self.first, self.last
        )
    }
}

impl std::error::Error for OutsidePolar {}

impl XfoilPolar {
    /// The first and last alpha of the rows.
    ///
    /// # Panics
    /// If the polar has no rows ([`read_xfoil_polar`] never returns one)
    /// or no alpha column.
    #[must_use]
    pub fn alpha_range(&self) -> (f64, f64) {
        let k = self.column("alpha").expect("an alpha column");
        (self.rows[0][k], self.rows[self.rows.len() - 1][k])
    }

    /// CL, CD and CM at `alpha`, linear in alpha between the two rows
    /// around it; at a row's alpha, that row's values exactly.
    ///
    /// # Errors
    /// [`OutsidePolar`] when `alpha` lies outside [`Self::alpha_range`]
    /// (or is NaN).
    ///
    /// # Panics
    /// If the polar lacks one of [`REQUIRED_COLUMNS`] or has no rows.
    pub fn at_alpha(&self, alpha: f64) -> Result<PolarPoint, OutsidePolar> {
        let col = |name| self.column(name).expect("the polar's required columns");
        let (ka, kl, kd, km) = (col("alpha"), col("CL"), col("CD"), col("CM"));
        let (first, last) = self.alpha_range();
        if !(first..=last).contains(&alpha) {
            return Err(OutsidePolar { alpha, first, last });
        }
        let point = |r: &[f64]| PolarPoint {
            cl: r[kl],
            cd: r[kd],
            cm: r[km],
        };
        // The first row whose alpha is not below the one asked for.
        let i = self.rows.partition_point(|r| r[ka] < alpha);
        let hi = &self.rows[i];
        if hi[ka] == alpha {
            return Ok(point(hi));
        }
        let lo = &self.rows[i - 1];
        let t = (alpha - lo[ka]) / (hi[ka] - lo[ka]);
        let lerp = |k: usize| lo[k] + t * (hi[k] - lo[k]);
        Ok(PolarPoint {
            cl: lerp(kl),
            cd: lerp(kd),
            cm: lerp(km),
        })
    }
}

/// Why an XFOIL polar has no [`PolarSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToSetError {
    /// The file had no Mach line (or no Reynolds number on it).
    NoReynolds,
    /// The Mach line had no Mach number.
    NoMach,
}

impl fmt::Display for ToSetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoReynolds => "the polar has no Reynolds number (no `Re =` on a Mach line)",
            Self::NoMach => "the polar has no Mach number (no `Mach =` line)",
        })
    }
}

impl std::error::Error for ToSetError {}

impl XfoilPolar {
    /// The polar as a [`PolarSet`] (alpha, CL, CD and CM with the header's
    /// Reynolds and Mach numbers), so several XFOIL files combine into one
    /// CSV with [`write_polar_csv`].
    ///
    /// # Errors
    /// [`ToSetError`] when the header lacks the Mach or Reynolds number.
    ///
    /// # Panics
    /// If the polar lacks one of [`REQUIRED_COLUMNS`].
    pub fn to_set(&self) -> Result<PolarSet, ToSetError> {
        let mach = self.mach.ok_or(ToSetError::NoMach)?;
        let reynolds = self.reynolds.ok_or(ToSetError::NoReynolds)?;
        let col = |name| self.values(name).expect("the polar's required columns");
        Ok(PolarSet {
            reynolds,
            mach,
            alpha: col("alpha"),
            cl: col("CL"),
            cd: col("CD"),
            cm: col("CM"),
        })
    }
}

impl PolarSet {
    /// CL, CD and CM at `alpha`, as [`XfoilPolar::at_alpha`]: linear in
    /// alpha between the rows around it, a row's values exactly at its
    /// alpha.
    ///
    /// # Errors
    /// [`OutsidePolar`] outside the set's alpha range (or for NaN).
    ///
    /// # Panics
    /// If the set has no rows ([`read_polar_csv`] never returns one).
    pub fn at_alpha(&self, alpha: f64) -> Result<PolarPoint, OutsidePolar> {
        let (first, last) = (self.alpha[0], self.alpha[self.alpha.len() - 1]);
        if !(first..=last).contains(&alpha) {
            return Err(OutsidePolar { alpha, first, last });
        }
        let i = self.alpha.partition_point(|&a| a < alpha);
        if self.alpha[i] == alpha {
            return Ok(PolarPoint {
                cl: self.cl[i],
                cd: self.cd[i],
                cm: self.cm[i],
            });
        }
        let t = (alpha - self.alpha[i - 1]) / (self.alpha[i] - self.alpha[i - 1]);
        let lerp = |v: &[f64]| v[i - 1] + t * (v[i] - v[i - 1]);
        Ok(PolarPoint {
            cl: lerp(&self.cl),
            cd: lerp(&self.cd),
            cm: lerp(&self.cm),
        })
    }
}

/// Why [`lookup`] has no answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LookupError {
    /// No set has this Mach number.
    NoMach(f64),
    /// The Reynolds number is not positive (log(Re) is the variable).
    BadReynolds(f64),
    /// The Reynolds number lies outside the sets of this Mach number.
    OutsideReynolds {
        /// The Reynolds number asked for.
        reynolds: f64,
        /// The lowest set's.
        first: f64,
        /// The highest set's.
        last: f64,
    },
    /// The angle lies outside a set that the answer needs.
    Alpha {
        /// That set's Reynolds number.
        reynolds: f64,
        /// The set's refusal.
        outside: OutsidePolar,
    },
}

impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoMach(m) => write!(f, "no polar for Mach {m}"),
            Self::BadReynolds(r) => write!(f, "Reynolds number {r} is not positive"),
            Self::OutsideReynolds {
                reynolds,
                first,
                last,
            } => write!(
                f,
                "Reynolds number {reynolds} is outside the polars' range {first} to {last}"
            ),
            Self::Alpha { reynolds, outside } => write!(f, "polar at Re {reynolds}: {outside}"),
        }
    }
}

impl std::error::Error for LookupError {}

/// CL, CD and CM at Reynolds number `reynolds` and angle `alpha` from the
/// sets of Mach number `mach` (exactly equal): each of the two sets whose
/// Reynolds numbers bracket `reynolds` looked up in alpha
/// ([`PolarSet::at_alpha`]), then linear in log(Re) between them; at a
/// set's Reynolds number, that set's lookup exactly.
///
/// # Errors
/// [`LookupError`].
pub fn lookup(
    sets: &[PolarSet],
    mach: f64,
    reynolds: f64,
    alpha: f64,
) -> Result<PolarPoint, LookupError> {
    let mut these: Vec<&PolarSet> = sets.iter().filter(|s| s.mach == mach).collect();
    if these.is_empty() {
        return Err(LookupError::NoMach(mach));
    }
    if reynolds.is_nan() || reynolds <= 0.0 {
        return Err(LookupError::BadReynolds(reynolds));
    }
    these.sort_by(|a, b| a.reynolds.total_cmp(&b.reynolds));
    let (first, last) = (these[0].reynolds, these[these.len() - 1].reynolds);
    if !(first..=last).contains(&reynolds) {
        return Err(LookupError::OutsideReynolds {
            reynolds,
            first,
            last,
        });
    }
    let at = |s: &PolarSet| {
        s.at_alpha(alpha).map_err(|outside| LookupError::Alpha {
            reynolds: s.reynolds,
            outside,
        })
    };
    let i = these.partition_point(|s| s.reynolds < reynolds);
    if these[i].reynolds == reynolds {
        return at(these[i]);
    }
    let (lo, hi) = (these[i - 1], these[i]);
    let (a, b) = (at(lo)?, at(hi)?);
    let t = (reynolds.pln() - lo.reynolds.pln()) / (hi.reynolds.pln() - lo.reynolds.pln());
    let lerp = |x: f64, y: f64| x + t * (y - x);
    Ok(PolarPoint {
        cl: lerp(a.cl, b.cl),
        cd: lerp(a.cd, b.cd),
        cm: lerp(a.cm, b.cm),
    })
}

/// Why [`lookup_mach`] has no answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MachLookupError {
    /// There are no sets.
    NoSets,
    /// The Mach number lies outside the sets' Mach numbers (or is NaN).
    OutsideMach {
        /// The Mach number asked for.
        mach: f64,
        /// The lowest set's.
        first: f64,
        /// The highest set's.
        last: f64,
    },
    /// A Mach number the answer needs has no answer ([`lookup`]'s error).
    At {
        /// That Mach number.
        mach: f64,
        /// [`lookup`]'s refusal there.
        error: LookupError,
    },
}

impl fmt::Display for MachLookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSets => write!(f, "no polars"),
            Self::OutsideMach { mach, first, last } => write!(
                f,
                "Mach {mach} is outside the polars' range {first} to {last}"
            ),
            Self::At { mach, error } => write!(f, "at Mach {mach}: {error}"),
        }
    }
}

impl std::error::Error for MachLookupError {}

/// [`lookup`] at any Mach number between the sets' own: at a set's Mach
/// number that [`lookup`] exactly; between two, [`lookup`] at the two
/// nearest Mach numbers around it, then linear in Mach.
///
/// # Errors
/// [`MachLookupError`]: a Mach number outside the sets' range, or a
/// [`lookup`] error at a Mach number the answer needs (naming it).
pub fn lookup_mach(
    sets: &[PolarSet],
    mach: f64,
    reynolds: f64,
    alpha: f64,
) -> Result<PolarPoint, MachLookupError> {
    let mut machs: Vec<f64> = sets.iter().map(|s| s.mach).collect();
    machs.sort_by(f64::total_cmp);
    machs.dedup();
    let (Some(&first), Some(&last)) = (machs.first(), machs.last()) else {
        return Err(MachLookupError::NoSets);
    };
    if !(first..=last).contains(&mach) {
        return Err(MachLookupError::OutsideMach { mach, first, last });
    }
    let at = |m: f64| {
        lookup(sets, m, reynolds, alpha).map_err(|error| MachLookupError::At { mach: m, error })
    };
    let i = machs.partition_point(|&m| m < mach);
    if machs[i] == mach {
        return at(mach);
    }
    let (lo, hi) = (machs[i - 1], machs[i]);
    let (a, b) = (at(lo)?, at(hi)?);
    let t = (mach - lo) / (hi - lo);
    let lerp = |x: f64, y: f64| x + t * (y - x);
    Ok(PolarPoint {
        cl: lerp(a.cl, b.cl),
        cd: lerp(a.cd, b.cd),
        cm: lerp(a.cm, b.cm),
    })
}
