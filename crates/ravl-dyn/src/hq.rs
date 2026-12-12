//! Handling-qualities levels of the eigenmodes after MIL-F-8785C (a RAVL
//! addition; AVL prints no ratings). The limits are the specification's
//! tables of short-period damping (Table IV), phugoid stability
//! (3.2.1.2), minimum Dutch roll frequency and damping (Table VI), spiral
//! stability (Table VIII) and the maximum roll-mode time constant
//! (Table IX).

use crate::names::{ModeInfo, ModeName};

/// Flight-phase category: A (non-terminal, rapid manoeuvring or precise
/// tracking), B (non-terminal, gradual manoeuvres) or C (terminal: take-off
/// and landing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Category {
    /// Category A.
    A,
    /// Category B.
    B,
    /// Category C.
    C,
}

/// Aircraft class: I small light, II medium weight and manoeuvrability
/// (land-based `IIL` or carrier-based `IIC`, which differ in Category C),
/// III large heavy, IV highly manoeuvrable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AircraftClass {
    /// Class I.
    I,
    /// Class II, land-based.
    #[cfg_attr(feature = "serde", serde(rename = "II-L"))]
    IIL,
    /// Class II, carrier-based.
    #[cfg_attr(feature = "serde", serde(rename = "II-C"))]
    IIC,
    /// Class III.
    III,
    /// Class IV.
    IV,
}

/// A flying-qualities level: 1 is satisfactory, 2 acceptable, 3
/// controllable; `Worse` fails Level 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Level {
    /// Level 1.
    One,
    /// Level 2.
    Two,
    /// Level 3.
    Three,
    /// Below Level 3.
    Worse,
}

/// The first level whose test passes.
fn first(tests: [bool; 3]) -> Level {
    [Level::One, Level::Two, Level::Three]
        .into_iter()
        .zip(tests)
        .find_map(|(l, ok)| ok.then_some(l))
        .unwrap_or(Level::Worse)
}

/// Short-period damping ratio (Table IV): Categories A and C need 0.35 to
/// 1.30 for Level 1 and 0.25 to 2.00 for Level 2, Category B 0.30 to 2.00
/// and 0.20 to 2.00; Level 3 needs at least 0.15.
#[must_use]
pub fn short_period_level(zeta: f64, cat: Category) -> Level {
    let (l1, l2) = match cat {
        Category::A | Category::C => ((0.35, 1.30), (0.25, 2.00)),
        Category::B => ((0.30, 2.00), (0.20, 2.00)),
    };
    let within = |(lo, hi): (f64, f64)| zeta >= lo && zeta <= hi;
    first([within(l1), within(l2), zeta >= 0.15])
}

/// Phugoid (3.2.1.2): damping ratio at least 0.04 for Level 1 and 0 for
/// Level 2; Level 3 allows an unstable phugoid whose time to double is at
/// least 55 s.
#[must_use]
pub fn phugoid_level(zeta: f64, time_to_double: Option<f64>) -> Level {
    first([
        zeta >= 0.04,
        zeta >= 0.0,
        zeta >= 0.0 || time_to_double.is_some_and(|t| t >= 55.0),
    ])
}

/// Dutch roll (Table VI): minimum damping ratio, damping times frequency
/// (rad/s) and frequency (rad/s) for each level.
#[must_use]
pub fn dutch_roll_level(zeta: f64, wn: f64, cat: Category, class: AircraftClass) -> Level {
    use AircraftClass as K;
    let w1 = match (cat, class) {
        (Category::A, K::I | K::IV) | (Category::C, K::I | K::IIC | K::IV) => 1.0,
        _ => 0.4,
    };
    let (z1, zw1) = match cat {
        Category::A => (0.19, 0.35),
        Category::B | Category::C => (0.08, 0.15),
    };
    let meets = |z: f64, zw: f64, w: f64| zeta >= z && zeta * wn >= zw && wn >= w;
    first([
        meets(z1, zw1, w1),
        meets(0.02, 0.05, 0.4),
        meets(0.0, f64::NEG_INFINITY, 0.4),
    ])
}

/// Roll mode (Table IX): maximum time constant (s) for each level.
/// `tau` is `1 / -lambda` of a stable roll mode; an unstable roll mode
/// (no time constant) is below Level 3.
#[must_use]
pub fn roll_level(tau: Option<f64>, cat: Category, class: AircraftClass) -> Level {
    use AircraftClass as K;
    let (l1, l2) = match (cat, class) {
        (Category::A, K::I | K::IV) | (Category::C, K::I | K::IIC | K::IV) => (1.0, 1.4),
        _ => (1.4, 3.0),
    };
    let Some(t) = tau else {
        return Level::Worse;
    };
    first([t <= l1, t <= l2, t <= 10.0])
}

/// Spiral (Table VIII): minimum time to double amplitude (s) of an
/// unstable spiral; a stable spiral (`None`) is Level 1.
#[must_use]
pub fn spiral_level(time_to_double: Option<f64>, cat: Category) -> Level {
    let Some(t) = time_to_double else {
        return Level::One;
    };
    let l1 = match cat {
        Category::A | Category::C => 12.0,
        Category::B => 20.0,
    };
    first([t >= l1, t >= 8.0, t >= 4.0])
}

/// The level of one named mode (see [`crate::names::mode_infos`]).
#[must_use]
pub fn mode_level(info: &ModeInfo, cat: Category, class: AircraftClass) -> Level {
    match info.name {
        ModeName::ShortPeriod => short_period_level(info.damping_ratio, cat),
        ModeName::Phugoid => phugoid_level(info.damping_ratio, info.time_to_double),
        ModeName::DutchRoll => {
            dutch_roll_level(info.damping_ratio, info.natural_frequency, cat, class)
        }
        ModeName::Roll => roll_level(
            info.time_to_half.map(|t| t / std::f64::consts::LN_2),
            cat,
            class,
        ),
        ModeName::Spiral => spiral_level(info.time_to_double, cat),
    }
}
