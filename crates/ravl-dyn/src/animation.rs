//! The aircraft's pose in MODE's `X` animation (aplotmd.f's `PLOTMD`,
//! with camera panning on: no baseline flight path), for the GUI: the eigenmode scaled
//! as AVL scales it (`EVNORM`, the user's factor `EIGENF`) and its real
//! part at each frame time (`EVREAL`) added to the trim attitude.

use crate::eigen::{Complex, Mode};
use crate::sysmat::{NSYS, ip, je};

/// `EVNORM`'s `EFRAC`: the largest scaled state change of the shown mode.
pub const EFRAC: f64 = 0.5;

/// `EVNORM`: the factor that makes the mode's largest state change
/// `EFRAC` of its reference (positions over `refl`, speeds over `refv`,
/// rates over `refv / refl`, Euler angles over 0.5 rad); 1 for a zero
/// vector.
// Ported from AVL 3.52 aplotmd.f: EVNORM
#[must_use]
pub fn evnorm(ev: &[Complex; NSYS], refl: f64, refv: f64) -> f64 {
    let refw = refv / refl;
    let refa = 0.5;
    let abs = |c: Complex| c.re.hypot(c.im);
    let mut rmax = 0.0f64;
    for (j, r) in [
        (je::X, refl),
        (je::Y, refl),
        (je::Z, refl),
        (je::U, refv),
        (je::V, refv),
        (je::W, refv),
        (je::P, refw),
        (je::Q, refw),
        (je::R, refw),
        (je::PH, refa),
        (je::TH, refa),
        (je::PS, refa),
    ] {
        let c = ev[j];
        rmax = rmax.max(abs(Complex {
            re: c.re / r,
            im: c.im / r,
        }));
    }
    if rmax == 0.0 { 1.0 } else { EFRAC / rmax }
}

/// One frame of the animation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeFrame {
    /// The frame's time, seconds.
    pub time: f64,
    /// The position change in Earth axes, in the geometry's length unit
    /// (`EVR(JEX..JEZ) / UNITL`).
    pub position: [f64; 3],
    /// Bank, elevation and heading, radians: the run case's trim attitude
    /// plus the mode's angle changes.
    pub angles: [f64; 3],
}

/// The frames of `mode` at `times` for a run case with parameters
/// `parval`, reference span `bref` and length unit `unitl`; `eigenf` is
/// the user's amplitude factor (AVL's `EIGENF`, 1 by default). Each frame
/// is the trim attitude plus `Re(EFAC exp(lambda t) v)`, with
/// `EFAC = evnorm(v, bref unitl, V) eigenf`.
// Ported from AVL 3.52 aplotmd.f: PLOTMD (the LCPAN pose)
// Ported from AVL 3.52 aplotmd.f: EVREAL
#[must_use]
pub fn mode_frames(
    mode: &Mode,
    parval: &[f64; ip::TOT],
    bref: f64,
    unitl: f64,
    eigenf: f64,
    times: &[f64],
) -> Vec<ModeFrame> {
    let dtr = std::f64::consts::PI / 180.0;
    let vee = parval[ip::VEE];
    let efac = evnorm(&mode.vector, bref * unitl, vee) * eigenf;
    let (sigma, omega) = (mode.value.re, mode.value.im);
    let base = [
        parval[ip::PHI] * dtr,
        parval[ip::THE] * dtr,
        parval[ip::PSI] * dtr,
    ];
    times
        .iter()
        .map(|&t| {
            // EVFAC = CEXP(EVAL*TIMED) * EFAC
            let g = (sigma * t).exp() * efac;
            let (s, c) = (omega * t).sin_cos();
            let f = Complex {
                re: g * c,
                im: g * s,
            };
            let evr = |j: usize| f.re * mode.vector[j].re - f.im * mode.vector[j].im;
            ModeFrame {
                time: t,
                position: [evr(je::X) / unitl, evr(je::Y) / unitl, evr(je::Z) / unitl],
                angles: [
                    base[0] + evr(je::PH),
                    base[1] + evr(je::TH),
                    base[2] + evr(je::PS),
                ],
            }
        })
        .collect()
}
