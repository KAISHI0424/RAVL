//! Generated test wings for the analytic checks (theory plan, T123).
//!
//! [`EllipticWing`] writes the `.avl` text of a flat, unswept wing with an
//! elliptic chord distribution `c(y) = c0 sqrt(1 - (2y/b)²)`, the planform
//! for which lifting-line theory gives a uniform downwash, `CL_α =
//! 2π / (1 + 2/AR)` and `CDi = CL² / (π AR)` (Anderson, *Fundamentals of
//! Aerodynamics*, 6th ed., section 5.3.1; Katz and Plotkin, *Low-Speed
//! Aerodynamics*, 2nd ed., section 8.1).
//!
//! The ellipse is sampled at sections placed evenly in angle,
//! `y_k = (b/2) sin θ_k` and `c_k = c0 cos θ_k` with `θ_k = k π / (2N)`,
//! like AVL's own `ellip.avl` sample. That puts more sections near the tip,
//! where the chord changes fastest. The quarter-chord line is straight
//! (x = 0), so the wing has no sweep at the line lifting-line theory uses.
//! Between sections AVL interpolates the chord linearly, so the modelled
//! planform is the inscribed polygon: its area is below the ellipse's by
//! a relative `O(1/N²)` ([`EllipticWing::polygon_half_area`]).
//!
//! The header gives the whole wing's values: `Sref` = the ellipse area
//! `π b c0 / 4`, `Bref` = b, `Cref` = the mean chord S/b (as `ellip.avl`
//! does), reference point at the root quarter chord, and y symmetry
//! (`IYsym = 1`), so only the right half is written.

use std::f64::consts::PI;
use std::fmt::Write as _;

/// An elliptic-chord wing to write as an `.avl` file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticWing {
    /// Aspect ratio b²/S of the whole (ellipse) wing.
    pub aspect_ratio: f64,
    /// Whole span b.
    pub span: f64,
    /// Number of section intervals on the half wing (N, sections N + 1).
    pub intervals: usize,
    /// Chordwise vortices (`Nchordwise`).
    pub n_chord: u32,
    /// `Cspace` (1.0 = cosine).
    pub c_space: f64,
    /// Spanwise strips per section interval (each section's `Nspan`).
    pub n_span: u32,
    /// `Sspace` of each interval (0.0 = equal).
    pub s_space: f64,
    /// Mach number in the header.
    pub mach: f64,
}

/// Why an [`EllipticWing`] can't be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WingError {
    /// Aspect ratio or span not finite and positive.
    BadSize,
    /// Fewer than one section interval, or no chordwise or spanwise panels.
    TooFewPanels,
    /// Mach not in 0 <= M < 1.
    BadMach,
}

impl Default for EllipticWing {
    fn default() -> Self {
        Self {
            aspect_ratio: 8.0,
            span: 2.0,
            intervals: 12,
            n_chord: 8,
            c_space: 1.0,
            n_span: 4,
            s_space: 0.0,
            mach: 0.0,
        }
    }
}

impl EllipticWing {
    /// Root chord c0 = 4 b / (π AR), from S = π b c0 / 4 and AR = b² / S.
    pub fn root_chord(&self) -> f64 {
        4.0 * self.span / (PI * self.aspect_ratio)
    }

    /// Area of the whole ellipse wing, π b c0 / 4 (= b² / AR).
    pub fn area(&self) -> f64 {
        PI * self.span * self.root_chord() / 4.0
    }

    /// Section `k` (0 = root, N = tip): (y, chord). The tip chord is 0.
    pub fn section(&self, k: usize) -> (f64, f64) {
        let n = self.intervals;
        if k == n {
            return (0.5 * self.span, 0.0);
        }
        let theta = k as f64 * PI / (2.0 * n as f64);
        (
            0.5 * self.span * theta.sin(),
            self.root_chord() * theta.cos(),
        )
    }

    /// Area of the half wing AVL models: the polygon through the section
    /// chords, `Σ (y_{k+1} − y_k)(c_k + c_{k+1}) / 2`.
    pub fn polygon_half_area(&self) -> f64 {
        (0..self.intervals)
            .map(|k| {
                let (y0, c0) = self.section(k);
                let (y1, c1) = self.section(k + 1);
                0.5 * (y1 - y0) * (c0 + c1)
            })
            .sum()
    }

    fn check(&self) -> Result<(), WingError> {
        let pos = |v: f64| v.is_finite() && v > 0.0;
        if !pos(self.aspect_ratio) || !pos(self.span) {
            return Err(WingError::BadSize);
        }
        if self.intervals == 0 || self.n_chord == 0 || self.n_span == 0 {
            return Err(WingError::TooFewPanels);
        }
        if !(self.mach.is_finite() && (0.0..1.0).contains(&self.mach)) {
            return Err(WingError::BadMach);
        }
        Ok(())
    }

    /// The `.avl` text. Numbers are written with Rust's shortest exact
    /// form, so the parsed file holds exactly the values above.
    ///
    /// # Errors
    /// [`WingError`] for a size, panel count or Mach that can't make a wing.
    pub fn avl_text(&self) -> Result<String, WingError> {
        self.check()?;
        let b = self.span;
        let s = self.area();
        let mut t = String::new();
        let _ = writeln!(
            t,
            "Elliptic wing AR {} N {}",
            self.aspect_ratio, self.intervals
        );
        let _ = writeln!(t, "#Mach\n{}", self.mach);
        t.push_str("#IYsym IZsym Zsym\n1 0 0.0\n");
        let _ = writeln!(t, "#Sref Cref Bref\n{s} {} {b}", s / b);
        t.push_str("#Xref Yref Zref\n0.0 0.0 0.0\n");
        t.push_str("SURFACE\nWing\n#Nchordwise Cspace\n");
        let _ = writeln!(t, "{} {}", self.n_chord, self.c_space);
        for k in 0..=self.intervals {
            let (y, c) = self.section(k);
            // Straight quarter-chord line at x = 0.
            let xle = -0.25 * c;
            let _ = writeln!(
                t,
                "SECTION\n#Xle Yle Zle Chord Ainc Nspan Sspace\n{xle} {y} 0.0 {c} 0.0 {} {}",
                self.n_span, self.s_space
            );
        }
        Ok(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_chord_gives_the_aspect_ratio() {
        for ar in [1.0, 4.0, 7.5, 30.0] {
            for b in [0.5, 2.0, 35.0] {
                let w = EllipticWing {
                    aspect_ratio: ar,
                    span: b,
                    ..Default::default()
                };
                assert!((b * b / w.area() / ar - 1.0).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn bad_input_is_refused() {
        let ok = EllipticWing::default();
        assert!(ok.avl_text().is_ok());
        for (w, e) in [
            (
                EllipticWing {
                    aspect_ratio: 0.0,
                    ..ok
                },
                WingError::BadSize,
            ),
            (
                EllipticWing {
                    aspect_ratio: f64::NAN,
                    ..ok
                },
                WingError::BadSize,
            ),
            (EllipticWing { span: -1.0, ..ok }, WingError::BadSize),
            (
                EllipticWing {
                    span: f64::INFINITY,
                    ..ok
                },
                WingError::BadSize,
            ),
            (EllipticWing { intervals: 0, ..ok }, WingError::TooFewPanels),
            (EllipticWing { n_chord: 0, ..ok }, WingError::TooFewPanels),
            (EllipticWing { n_span: 0, ..ok }, WingError::TooFewPanels),
            (EllipticWing { mach: 1.0, ..ok }, WingError::BadMach),
            (EllipticWing { mach: -0.1, ..ok }, WingError::BadMach),
        ] {
            assert_eq!(w.avl_text(), Err(e), "{w:?}");
        }
    }
}
