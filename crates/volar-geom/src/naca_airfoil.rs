//! NACA 4- and 5-digit sections as airfoil coordinates (task T2575).
//!
//! AVL's `NACA` keyword knows 4-digit sections only and takes a number such
//! as 23012 apart as if it were one (see [`crate::input::naca_warnings`]).
//! [`Naca::coordinates`] gives the published section as the outline an
//! `AFILE` holds, which AVL and VOLAR then read as any other airfoil.
//!
//! The 5-digit mean lines are those of Jacobs and Pinkerton (NACA Report
//! 537), with the constants tabulated in Ladson, Brooks, Hill and Sproles,
//! *Computer Program To Obtain Ordinates for NACA Airfoils* (NASA TM 4741).
//! The thickness is the 4-digit one ([`crate::naca_shape`]).

use crate::naca_shape::{TrailingEdge, half_thickness, mean_line, naca4_digits};
use volar_math::Portable;

/// The constants of a 5-digit mean line at its tabulated design lift
/// coefficient of 0.3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FiveDigitLine {
    /// Where the two parts of the line meet, as a chord fraction.
    pub r: f64,
    /// The front part's third derivative of the height.
    pub k1: f64,
    /// The rear part's third derivative over the front's: 0 for a straight
    /// rear part, above 0 for a reflexed line.
    pub k2_k1: f64,
}

/// The constants for the second digit `position` (the maximum camber lies
/// at 5 % chord per digit) and the third (`reflexed` or not); `None` for a
/// line that was never published: only positions 1 to 5, and 2 to 5 with
/// reflex, exist.
#[allow(clippy::approx_constant, reason = "0.3180 is tabulated, not 1/pi")]
pub fn five_digit_line(position: u32, reflexed: bool) -> Option<FiveDigitLine> {
    let (r, k1, k2_k1) = match (position, reflexed) {
        (1, false) => (0.0580, 361.400, 0.0),
        (2, false) => (0.1260, 51.640, 0.0),
        (3, false) => (0.2025, 15.957, 0.0),
        (4, false) => (0.2900, 6.643, 0.0),
        (5, false) => (0.3910, 3.230, 0.0),
        (2, true) => (0.1300, 51.990, 0.000764),
        (3, true) => (0.2170, 15.793, 0.00677),
        (4, true) => (0.3180, 6.520, 0.0303),
        (5, true) => (0.4410, 3.191, 0.1355),
        _ => return None,
    };
    Some(FiveDigitLine { r, k1, k2_k1 })
}

impl FiveDigitLine {
    /// Height and slope at chord fraction `x`:
    ///
    /// - ahead of `r`: `z = k1/6 ((x - r)^3 - K (1 - r)^3 x - r^3 x + r^3)`,
    /// - from `r` on: `z = k1/6 (K (x - r)^3 - K (1 - r)^3 x - r^3 x + r^3)`,
    ///
    /// with `K = k2/k1`, which is 0 without reflex: the rear part is then
    /// the straight line `k1 r^3 (1 - x) / 6`.
    pub fn at(&self, x: f64) -> (f64, f64) {
        let FiveDigitLine { r, k1, k2_k1 } = *self;
        let d = x - r;
        let cubic = if x < r { 1.0 } else { k2_k1 };
        let r3 = r * r * r;
        // The straight share of both parts: r^3 at x = 0, -K (1 - r)^3 at 1.
        let end = k2_k1 * (1.0 - r).powi(3);
        let z = k1 / 6.0 * (cubic * d * d * d + r3 * (1.0 - x) - end * x);
        let slope = k1 / 6.0 * (3.0 * cubic * d * d - r3 - end);
        (z, slope)
    }
}

/// A NACA 4- or 5-digit section.
#[derive(Debug, Clone, PartialEq)]
pub struct Naca {
    digits: String,
    line: Line,
    /// Thickness, a fraction of the chord.
    thickness: f64,
    /// The thickness in percent, if it is not the digits' (T2580).
    percent: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Line {
    /// Maximum camber and its position.
    Four { c: f64, p: f64 },
    /// The constants, and the design lift coefficient over 0.3.
    Five { line: FiveDigitLine, scale: f64 },
}

/// The greatest thickness [`Naca::parse`] takes, in percent of the chord:
/// thicker sections were never published, and with camber they fold.
pub const MAX_THICKNESS: u32 = 40;

impl Naca {
    /// The section `designation` names: 4 or 5 digits, such as `2412`,
    /// `23012` or `23112` (reflexed).
    ///
    /// # Errors
    /// Why no such section exists.
    pub fn parse(designation: &str) -> Result<Naca, String> {
        let d = designation.trim();
        let no = |why: &str| Err(format!("NACA {d}: {why}"));
        if !d.bytes().all(|b| b.is_ascii_digit()) || !(4..=5).contains(&d.len()) {
            return no("give the 4 or 5 digits of a NACA section, such as 2412 or 23012");
        }
        let n: Vec<u32> = d.bytes().map(|b| u32::from(b - b'0')).collect();
        let percent = 10 * n[n.len() - 2] + n[n.len() - 1];
        if percent == 0 {
            return no("the last two digits, the thickness, are 0");
        }
        if percent > MAX_THICKNESS {
            return no("the last two digits, the thickness, are at most 40 (% of the chord)");
        }
        let thickness = f64::from(percent) / 100.0;
        let line = if d.len() == 4 {
            if n[0] > 0 && n[1] == 0 {
                return no("a camber (the first digit) needs its position (the second)");
            }
            let (c, p, _) = naca4_digits((n[0] * 1000 + n[1] * 100) as i32);
            // Without camber the position means nothing.
            Line::Four { c, p }
        } else {
            if n[0] == 0 {
                return no("the first digit, the design lift, is 0");
            }
            let reflexed = match n[2] {
                0 => false,
                1 => true,
                _ => return no("the third digit is 0, or 1 for a reflexed mean line"),
            };
            let Some(line) = five_digit_line(n[1], reflexed) else {
                return no(if reflexed {
                    "a reflexed mean line has 2 to 5 as its second digit"
                } else {
                    "the second digit, the camber's position, is 1 to 5"
                });
            };
            Line::Five {
                line,
                scale: f64::from(n[0]) / 2.0,
            }
        };
        Ok(Naca {
            digits: d.to_string(),
            line,
            thickness,
            percent: None,
        })
    }

    /// This section with a thickness of `percent` of the chord instead of
    /// its last two digits' (T2580): the published thickness is in
    /// proportion to it, and the mean line does not depend on it.
    ///
    /// # Errors
    /// For a thickness that is not above 0 and at most [`MAX_THICKNESS`].
    pub fn with_thickness(self, percent: f64) -> Result<Naca, String> {
        if !(percent > 0.0 && percent <= f64::from(MAX_THICKNESS)) {
            return Err(format!(
                "{}: a thickness of {percent} %: it is above 0 and at most {MAX_THICKNESS} (% of \
                 the chord)",
                self.name()
            ));
        }
        let thickness = percent / 100.0;
        let (_, own) = self.digits.split_at(self.digits.len() - 2);
        let own = own.parse() == Ok(percent);
        Ok(Naca {
            thickness,
            percent: (!own).then_some(percent),
            ..self
        })
    }

    /// The thickness [`Naca::with_thickness`] gave, in percent; `None` for
    /// the digits' own.
    pub fn own_thickness(&self) -> Option<f64> {
        self.percent
    }

    /// `NACA 23012`, or `NACA 23012 at 11.5 % thickness`.
    pub fn name(&self) -> String {
        match self.percent {
            None => format!("NACA {}", self.digits),
            Some(p) => format!("NACA {} at {p} % thickness", self.digits),
        }
    }

    /// Height and slope of the mean line at chord fraction `x`.
    pub fn mean_line(&self, x: f64) -> (f64, f64) {
        match self.line {
            Line::Four { c, p } => mean_line(c, p, x),
            Line::Five { line, scale } => {
                let (z, slope) = line.at(x);
                (scale * z, scale * slope)
            }
        }
    }

    /// Upper and lower surface points `[x, z]` at mean-line station `x`,
    /// the half-thickness laid off normal to the mean line.
    pub fn surface_points(&self, x: f64, te: TrailingEdge) -> ([f64; 2], [f64; 2]) {
        let (z, slope) = self.mean_line(x);
        let y = half_thickness(self.thickness, x, te);
        let (s, c) = slope.patan().psin_cos();
        ([x - y * s, z + y * c], [x + y * s, z - y * c])
    }

    /// The outline from the upper trailing edge round the leading edge,
    /// which is `[0, 0]`, to the lower trailing edge: `n` points (at least
    /// 2) on each surface at cosine-spaced stations, `2 n - 1` in all.
    pub fn coordinates(&self, n: usize, te: TrailingEdge) -> Vec<[f64; 2]> {
        let (upper, lower): (Vec<_>, Vec<_>) = crate::loft::cosine_stations(n.max(2))
            .into_iter()
            .map(|x| self.surface_points(x, te))
            .unzip();
        upper
            .into_iter()
            .skip(1)
            .rev()
            .chain([[0.0, 0.0]])
            .chain(lower.into_iter().skip(1))
            .collect()
    }

    /// The text of an airfoil file with [`Naca::coordinates`]: the
    /// section's name, then an `x y` line per point with 7 decimals.
    pub fn file_text(&self, n: usize, te: TrailingEdge) -> String {
        let mut out = format!("{}\n", self.name());
        for [x, y] in self.coordinates(n, te) {
            out.push_str(&format!("{} {}\n", number(x), number(y)));
        }
        out
    }
}

/// `x` with 7 decimals, 10 characters wide, and no `-0.0000000`.
fn number(x: f64) -> String {
    let t = format!("{x:10.7}");
    if t.trim_start() == "-0.0000000" {
        " 0.0000000".to_string()
    } else {
        t
    }
}
