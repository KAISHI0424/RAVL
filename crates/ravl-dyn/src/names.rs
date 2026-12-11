//! Names and handling qualities of the eigenmodes (not in AVL, which
//! prints the eigenvalues and eigenvectors only).

use crate::eigen::Mode;
use crate::sysmat::je;

/// The classical aircraft modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeName {
    /// Longitudinal, mostly angle of attack and pitch (w and q).
    ShortPeriod,
    /// Longitudinal, mostly speed and pitch angle (u and theta).
    Phugoid,
    /// Lateral oscillation of sideslip and yaw.
    DutchRoll,
    /// Lateral, mostly bank angle and roll rate (a real mode).
    Roll,
    /// Lateral, mostly heading and yaw rate (a real mode).
    Spiral,
}

impl ModeName {
    /// The usual English name.
    pub fn label(self) -> &'static str {
        match self {
            Self::ShortPeriod => "short period",
            Self::Phugoid => "phugoid",
            Self::DutchRoll => "Dutch roll",
            Self::Roll => "roll",
            Self::Spiral => "spiral",
        }
    }
}

/// A named mode with its frequency, damping and time scales.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModeInfo {
    /// The mode's name.
    pub name: ModeName,
    /// Natural frequency |lambda|, rad/s.
    pub natural_frequency: f64,
    /// Damping ratio -Re(lambda) / |lambda| (1 for a stable real mode, -1
    /// for an unstable one).
    pub damping_ratio: f64,
    /// Period 2 pi / |Im(lambda)| of an oscillatory mode, s.
    pub period: Option<f64>,
    /// Time to half amplitude ln 2 / -Re(lambda) of a decaying mode, s.
    pub time_to_half: Option<f64>,
    /// Time to double amplitude ln 2 / Re(lambda) of a growing mode, s.
    pub time_to_double: Option<f64>,
}

/// Names `mode` from its eigenvector and gives its time scales. The
/// longitudinal part (u/V, w/V, theta and q/|lambda|) and the lateral part
/// (v/V, phi, p/|lambda| and r/|lambda|) are compared, leaving out the
/// position and heading states; then a longitudinal mode is the phugoid
/// when u/V outweighs w/V and the short period otherwise, and a lateral
/// mode is the Dutch roll when it oscillates, the roll mode when phi
/// outweighs r/|lambda| and the spiral otherwise. `vee` is the flight
/// speed in the units of the state's velocities.
pub fn mode_info(mode: &Mode, vee: f64) -> ModeInfo {
    let s = Shares::of(mode, vee);
    let name = if s.longitudinal() {
        if s.u > s.w {
            ModeName::Phugoid
        } else {
            ModeName::ShortPeriod
        }
    } else if mode.value.im != 0.0 {
        ModeName::DutchRoll
    } else if s.ph > s.r {
        ModeName::Roll
    } else {
        ModeName::Spiral
    };
    info(mode, name)
}

/// [`mode_info`] for all the modes of one run case, which names them
/// better when their motions are clear: when exactly four modes are
/// longitudinal, the two fastest (largest |lambda|) are the short period
/// and the two slowest the phugoid, whether they oscillate or not (an
/// overdamped short period is two real modes); when exactly two real modes
/// are lateral, the faster is the roll mode and the slower the spiral.
/// Otherwise each mode is named alone, as [`mode_info`] does.
pub fn mode_infos(modes: &[Mode], vee: f64) -> Vec<ModeInfo> {
    let mut out: Vec<ModeInfo> = modes.iter().map(|m| mode_info(m, vee)).collect();
    let size = |k: usize| modes[k].value.re.hypot(modes[k].value.im);
    let by_size = |mut ks: Vec<usize>| {
        ks.sort_by(|&a, &b| size(a).total_cmp(&size(b)));
        ks
    };
    let lon = by_size(
        (0..modes.len())
            .filter(|&k| Shares::of(&modes[k], vee).longitudinal())
            .collect(),
    );
    if lon.len() == 4 {
        for (n, &k) in lon.iter().enumerate() {
            let name = if n < 2 {
                ModeName::Phugoid
            } else {
                ModeName::ShortPeriod
            };
            out[k] = info(&modes[k], name);
        }
    }
    let lat_real = by_size(
        (0..modes.len())
            .filter(|&k| modes[k].value.im == 0.0 && !Shares::of(&modes[k], vee).longitudinal())
            .collect(),
    );
    if lat_real.len() == 2 {
        out[lat_real[0]] = info(&modes[lat_real[0]], ModeName::Spiral);
        out[lat_real[1]] = info(&modes[lat_real[1]], ModeName::Roll);
    }
    out
}

/// The state shares of a mode's eigenvector that name it.
struct Shares {
    u: f64,
    w: f64,
    ph: f64,
    r: f64,
    lon: f64,
    lat: f64,
}

impl Shares {
    fn of(mode: &Mode, vee: f64) -> Self {
        let size = mode.value.re.hypot(mode.value.im);
        let c = |j: usize| mode.vector[j].re.hypot(mode.vector[j].im);
        let (u, w, th, q) = (c(je::U) / vee, c(je::W) / vee, c(je::TH), c(je::Q) / size);
        let (v, ph, p, r) = (c(je::V) / vee, c(je::PH), c(je::P) / size, c(je::R) / size);
        Self {
            u,
            w,
            ph,
            r,
            lon: u * u + w * w + th * th + q * q,
            lat: v * v + ph * ph + p * p + r * r,
        }
    }

    fn longitudinal(&self) -> bool {
        self.lon >= self.lat
    }
}

/// `mode`'s time scales under `name`.
fn info(mode: &Mode, name: ModeName) -> ModeInfo {
    let (re, im) = (mode.value.re, mode.value.im);
    let size = re.hypot(im);
    let ln2 = std::f64::consts::LN_2;
    ModeInfo {
        name,
        natural_frequency: size,
        damping_ratio: -re / size,
        period: (im != 0.0).then(|| 2.0 * std::f64::consts::PI / im.abs()),
        time_to_half: (re < 0.0).then(|| ln2 / -re),
        time_to_double: (re > 0.0).then(|| ln2 / re),
    }
}
