//! The aircraft's pose in MODE's `X` animation (aplotmd.f's `PLOTMD`,
//! with camera panning on: no baseline flight path), for the GUI: the eigenmode scaled
//! as AVL scales it (`EVNORM`, the user's factor `EIGENF`) and its real
//! part at each frame time (`EVREAL`) added to the trim attitude.

use crate::autil::{rateki3, rotens3};
use crate::eigen::{Complex, Mode};
use crate::sysmat::{NSYS, ip, je};
use volar_math::Portable;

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
    let abs = |c: Complex| c.re.phypot(c.im);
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
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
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
    let base = [
        parval[ip::PHI] * dtr,
        parval[ip::THE] * dtr,
        parval[ip::PSI] * dtr,
    ];
    times
        .iter()
        .map(|&t| pose(mode, efac, t, [0.0; 3], base, unitl))
        .collect()
}

/// The pose at time `t`: `Re(efac exp(lambda t) v)` added to a baseline
/// position (AVL length units) and attitude (radians): EVREAL's part.
fn pose(mode: &Mode, efac: f64, t: f64, pos: [f64; 3], ang: [f64; 3], unitl: f64) -> ModeFrame {
    let (sigma, omega) = (mode.value.re, mode.value.im);
    // EVFAC = CEXP(EVAL*TIMED) * EFAC
    let g = (sigma * t).pexp() * efac;
    let (s, c) = (omega * t).psin_cos();
    let f = Complex {
        re: g * c,
        im: g * s,
    };
    let evr = |j: usize| f.re * mode.vector[j].re - f.im * mode.vector[j].im;
    ModeFrame {
        time: t,
        position: [
            pos[0] + evr(je::X) / unitl,
            pos[1] + evr(je::Y) / unitl,
            pos[2] + evr(je::Z) / unitl,
        ],
        angles: [
            ang[0] + evr(je::PH),
            ang[1] + evr(je::TH),
            ang[2] + evr(je::PS),
        ],
    }
}

/// One point of the baseline flight path (camera panning off).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PathPoint {
    /// Time, seconds (AVL's `TIMED`, summed frame by frame).
    pub time: f64,
    /// Position in Earth axes, AVL length units, from the origin at time 0.
    pub position: [f64; 3],
    /// Bank, elevation and heading, radians.
    pub angles: [f64; 3],
}

/// The trimmed aircraft's flight path at `frames` frames `dtimed` seconds
/// apart, starting at the origin with the run case's attitude: AVL's
/// predictor-corrector over each frame with the body rates `WROT` and the
/// freestream `VINF` of the run case (`NTIME` substeps of at most 0.02 rad
/// of the largest rate).
// Ported from AVL 3.52 aplotmd.f: PLOTMD (the baseline path, LCPAN off)
#[must_use]
pub fn baseline_path(
    parval: &[f64; ip::TOT],
    bref: f64,
    cref: f64,
    unitl: f64,
    dtimed: f64,
    frames: usize,
) -> Vec<PathPoint> {
    let dtr = std::f64::consts::PI / 180.0;
    let (alfa, beta) = (parval[ip::ALFA] * dtr, parval[ip::BETA] * dtr);
    // VINFAB
    let vinf = [
        alfa.pcos() * beta.pcos(),
        -beta.psin(),
        alfa.psin() * beta.pcos(),
    ];
    let wrot = [
        parval[ip::ROTX] * 2.0 / bref,
        parval[ip::ROTX + 1] * 2.0 / cref,
        parval[ip::ROTX + 2] * 2.0 / bref,
    ];
    let wrmax = wrot[0].abs().max(wrot[1].abs()).max(wrot[2].abs());
    let mut pos = [0.0; 3];
    let mut ang = [
        parval[ip::PHI] * dtr,
        parval[ip::THE] * dtr,
        parval[ip::PSI] * dtr,
    ];
    let mut timed = 0.0;
    let mut out = Vec::with_capacity(frames);
    let rates =
        |rt: &[[f64; 3]; 3], k: usize| rt[k][0] * wrot[0] + rt[k][1] * wrot[1] + rt[k][2] * wrot[2];
    for frame in 0..frames {
        if frame > 0 {
            timed += dtimed;
            let dtime = dtimed * parval[ip::VEE] / unitl;
            let damax = wrmax * dtime;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let ntime = ((damax / 0.02) as usize).max(1);
            #[allow(clippy::cast_precision_loss)]
            let dt = dtime / ntime as f64;
            for _ in 0..ntime {
                let (rt, _) = rateki3(ang);
                let dang: [f64; 3] = std::array::from_fn(|k| dt * rates(&rt, k));
                let angp: [f64; 3] = std::array::from_fn(|k| ang[k] + dang[k]);
                let (rt, _) = rateki3(angp);
                let angp: [f64; 3] =
                    std::array::from_fn(|k| ang[k] + 0.25 * (dang[k] + dt * rates(&rt, k)));
                let (rt, _) = rateki3(angp);
                let (tt, _) = rotens3(angp);
                for k in 0..3 {
                    pos[k] -= dt * (tt[k][0] * vinf[0] + tt[k][1] * vinf[1] + tt[k][2] * vinf[2]);
                    ang[k] += dt * rates(&rt, k);
                }
            }
        }
        out.push(PathPoint {
            time: timed,
            position: pos,
            angles: ang,
        });
    }
    out
}

/// [`mode_frames`] with camera panning off: each frame's pose is the
/// [`baseline_path`] point plus the scaled mode at that point's time.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn moving_mode_frames(
    mode: &Mode,
    parval: &[f64; ip::TOT],
    bref: f64,
    cref: f64,
    unitl: f64,
    eigenf: f64,
    dtimed: f64,
    frames: usize,
) -> Vec<ModeFrame> {
    let efac = evnorm(&mode.vector, bref * unitl, parval[ip::VEE]) * eigenf;
    baseline_path(parval, bref, cref, unitl, dtimed, frames)
        .iter()
        .map(|p| pose(mode, efac, p.time, p.position, p.angles, unitl))
        .collect()
}

/// The header of [`frames_csv`].
pub const FRAMES_CSV_HEADER: &str = "time,x,y,z,phi,theta,psi";

/// Animation frames as CSV for the GUI: [`FRAMES_CSV_HEADER`], then one
/// line per frame (time, position, angles in radians), each number in
/// Rust's `{:?}` form, which reads back to the same bits.
#[must_use]
pub fn frames_csv(frames: &[ModeFrame]) -> String {
    let mut out = String::from(FRAMES_CSV_HEADER);
    out.push('\n');
    for f in frames {
        out.push_str(&format!("{:?}", f.time));
        for v in f.position.iter().chain(&f.angles) {
            out.push_str(&format!(",{v:?}"));
        }
        out.push('\n');
    }
    out
}

/// Why a frames CSV could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramesCsvError {
    /// The first line is not [`FRAMES_CSV_HEADER`].
    Header(String),
    /// A line has another number of fields than seven.
    Fields {
        /// The line, 1-based.
        line: usize,
        /// Its number of fields.
        found: usize,
    },
    /// A field is not a number.
    Number {
        /// The line, 1-based.
        line: usize,
        /// The column, 1-based.
        column: usize,
        /// The field's text.
        text: String,
    },
}

impl std::fmt::Display for FramesCsvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Header(h) => write!(
                f,
                "line 1: expected the header {FRAMES_CSV_HEADER:?}, found {h:?}"
            ),
            Self::Fields { line, found } => write!(f, "line {line}: {found} fields, expected 7"),
            Self::Number { line, column, text } => {
                write!(f, "line {line}, column {column}: {text:?} is not a number")
            }
        }
    }
}

impl std::error::Error for FramesCsvError {}

/// Reads a CSV that [`frames_csv`] wrote (CRLF line ends and a last line
/// without its end accepted) back into the frames.
///
/// # Errors
/// On another header, a line with another number of fields, or a field
/// that is not a number.
pub fn read_frames_csv(text: &str) -> Result<Vec<ModeFrame>, FramesCsvError> {
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("").trim_end_matches('\r');
    if header != FRAMES_CSV_HEADER {
        return Err(FramesCsvError::Header(header.to_string()));
    }
    let mut out = Vec::new();
    for (k, l) in lines.enumerate() {
        let line = k + 2;
        let fields: Vec<&str> = l.trim_end_matches('\r').split(',').collect();
        if fields.len() != 7 {
            return Err(FramesCsvError::Fields {
                line,
                found: fields.len(),
            });
        }
        let mut n = [0.0; 7];
        for (c, (f, v)) in fields.iter().zip(&mut n).enumerate() {
            *v = f.parse().map_err(|_| FramesCsvError::Number {
                line,
                column: c + 1,
                text: (*f).to_string(),
            })?;
        }
        out.push(ModeFrame {
            time: n[0],
            position: [n[1], n[2], n[3]],
            angles: [n[4], n[5], n[6]],
        });
    }
    Ok(out)
}

/// Every mode's animation frames for a MODE session, in one call for the
/// GUI: the frame times are the session's `T` settings' movie frames
/// ([`crate::modetime::movie_frames`]), the amplitude factor is AVL's
/// default `EIGENF` = 1, and the run case is `parval` (with `bref`,
/// `unitl`) of the session's modes.
///
/// # Errors
/// [`crate::modetime::FrameError`] when the session's settings give no
/// valid frame times.
pub fn session_frames(
    session: &crate::modemenu::ModeSession,
    modes: &[Mode],
    parval: &[f64; ip::TOT],
    bref: f64,
    unitl: f64,
) -> Result<Vec<Vec<ModeFrame>>, crate::modetime::FrameError> {
    let times = crate::modetime::movie_frames(&session.time.settings)?;
    Ok(modes
        .iter()
        .map(|m| mode_frames(m, parval, bref, unitl, 1.0, &times))
        .collect())
}

/// MODE's `G` movie toggle (`LSVMOV`) for the GUI: when the session has
/// it on, writes each mode's frames (from [`session_frames`]) with
/// [`frames_csv`] to `<name>_mode<k>.csv` in `dir` (`k` from 1) and
/// returns the paths; with it off writes nothing.
///
/// # Errors
/// The first file that cannot be written, as `"<os message>: <path>"`.
pub fn save_session_frames(
    session: &crate::modemenu::ModeSession,
    dir: &std::path::Path,
    name: &str,
    frames: &[Vec<ModeFrame>],
) -> Result<Vec<std::path::PathBuf>, String> {
    if !session.lsvmov {
        return Ok(Vec::new());
    }
    let mut paths = Vec::with_capacity(frames.len());
    for (k, f) in frames.iter().enumerate() {
        let path = dir.join(format!("{name}_mode{}.csv", k + 1));
        std::fs::write(&path, frames_csv(f)).map_err(|e| format!("{e}: {}", path.display()))?;
        paths.push(path);
    }
    Ok(paths)
}
