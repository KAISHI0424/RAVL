//! AVL's trimmed-flight setups (`TRMSET`, atrim.f, the `C1` command of the
//! `OPER` menu): from a run case's bank angle, CL, velocity, density,
//! gravity and mass, the velocity or CL, turn radius and load factor of
//! level or banked horizontal flight, and the CL and rotation-rate
//! constraints that trim the case to it (T094).

use super::mass::MassValues;
use super::read::RunTables;
use super::tables::{Constraint, IPTOT, Parameter, Variable};

/// The reference area, chord and span (in `Lunit`), from the `.avl` file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightReferences {
    /// `SREF`.
    pub sref: f64,
    /// `CREF`.
    pub cref: f64,
    /// `BREF`.
    pub bref: f64,
}

/// `ITRIM` of a level or banked flight case not yet converged.
pub const LEVEL_FLIGHT_UNCONVERGED: i32 = -1;

impl RunTables {
    /// `TRMSET`'s setup for level or banked horizontal flight (`C1`), on
    /// run case `ir` (from 1), with the mass file's defaults and length
    /// unit `m` ([`MassValues::from_file`]). As AVL:
    ///
    /// - a CL of zero takes the value of a CL constraint, if a variable is
    ///   driven by one;
    /// - the case is tagged as a level-flight trim not yet converged
    ///   (`ITRIM` = -1);
    /// - a density, gravity or mass of zero or less takes the defaults
    ///   (`RHO0`, `GEE0`, `RMASS0`);
    /// - a velocity of zero or less is set from the CL (if the CL is
    ///   positive), then a CL of zero or less from the velocity (if it is
    ///   positive); the turn radius, load factor (1/cos(bank)) and
    ///   elevation (0) are set;
    /// - alpha is driven by CL, and the three rates by their own values
    ///   (`pb/2V` = 0, `qc/2V` and `rb/2V` from the turn).
    ///
    /// Returns the lines AVL prints, blank ones included; `ITRIM` becomes
    /// [`LEVEL_FLIGHT_UNCONVERGED`] (the tables do not keep it).
    ///
    /// # Panics
    /// If case `ir` is not in the tables.
    pub fn level_flight_setup(
        &mut self,
        ir: usize,
        refs: FlightReferences,
        m: &MassValues,
    ) -> Vec<String> {
        let k = ir - 1;
        level_flight(
            &mut self.icon[k],
            &mut self.conval[k],
            &mut self.parval[k],
            ir,
            refs,
            m,
        )
    }
}

/// [`RunTables::level_flight_setup`] on one case's `ICON`, `CONVAL` and
/// `PARVAL`.
// Ported from AVL 3.52 atrim.f: TRMSET (label 100 to the KTRIM = 1 loop)
pub fn level_flight(
    icon: &mut [usize],
    conval: &mut [f64],
    p: &mut [f64; IPTOT],
    ir: usize,
    refs: FlightReferences,
    m: &MassValues,
) -> Vec<String> {
    let mut out = Vec::new();
    let ip = |k: Parameter| k as usize;
    let iccl = Constraint::Cl.index();
    if p[ip(Parameter::Cl)] == 0.0 && icon.contains(&iccl) {
        out.push(String::new());
        out.push("        Setting trim CL from current CL constraint".to_string());
        p[ip(Parameter::Cl)] = conval[iccl - 1];
    }
    out.push(String::new());
    if p[ip(Parameter::Density)] <= 0.0 {
        p[ip(Parameter::Density)] = m.density;
    }
    if p[ip(Parameter::Gravity)] <= 0.0 {
        p[ip(Parameter::Gravity)] = m.gravity;
    }
    if p[ip(Parameter::Mass)] <= 0.0 {
        p[ip(Parameter::Mass)] = m.mass;
    }
    level_flight_recompute(icon, conval, p, ir, refs, m.length_unit, &mut out);
    out
}

/// The part of [`level_flight`] that `TRMSET` reruns after each command of
/// its `C1` menu (label 5: `B` sets the bank angle and clears the
/// velocity, `C` sets the CL and clears the velocity and turn radius):
/// the velocity or CL, turn radius, load factor, elevation and the
/// constraints, from the parameters as they are. `unitl` is the length
/// unit ([`MassValues::length_unit`]); AVL's messages are appended to
/// `out`.
// Ported from AVL 3.52 atrim.f: TRMSET (label 5, the KTRIM = 1 loop)
pub fn level_flight_recompute(
    icon: &mut [usize],
    conval: &mut [f64],
    p: &mut [f64; IPTOT],
    ir: usize,
    refs: FlightReferences,
    unitl: f64,
    out: &mut Vec<String>,
) {
    let ip = |k: Parameter| k as usize;
    let iccl = Constraint::Cl.index();
    let crefd = refs.cref * unitl;
    let brefd = refs.bref * unitl;
    let srefd = refs.sref * (unitl * unitl);
    let msg = |what: &str| format!("     .. setting new {what} for run case{ir:>3}");

    let phi = p[ip(Parameter::Bank)];
    let mut cl = p[ip(Parameter::Cl)];
    let mut vee = p[ip(Parameter::Velocity)];
    let rho = p[ip(Parameter::Density)];
    let gee = p[ip(Parameter::Gravity)];
    let rmass = p[ip(Parameter::Mass)];
    let dtr = 4.0 * 1.0f64.atan() / 180.0;
    let sinp = (phi * dtr).sin();
    let cosp = (phi * dtr).cos();
    if vee <= 0.0 && cl > 0.0 {
        vee = (2.0 * rmass * gee / (rho * srefd * cl * cosp)).sqrt();
        p[ip(Parameter::Velocity)] = vee;
        out.push(msg("velocity"));
    }
    if cl <= 0.0 && vee > 0.0 {
        cl = 2.0 * rmass * gee / (rho * srefd * (vee * vee) * cosp);
        p[ip(Parameter::Cl)] = cl;
        out.push(msg("CL"));
    }
    let rad = if sinp == 0.0 {
        0.0
    } else {
        (vee * vee) * cosp / (gee * sinp)
    };
    p[ip(Parameter::TurnRadius)] = rad;
    out.push(msg("turn radius"));
    p[ip(Parameter::LoadFactor)] = 1.0 / cosp;
    out.push(msg("load factor"));
    p[ip(Parameter::Elevation)] = 0.0;
    let (whx, why, whz) = if rad > 0.0 {
        (0.0, sinp * crefd / (2.0 * rad), cosp * brefd / (2.0 * rad))
    } else {
        (0.0, 0.0, 0.0)
    };
    conval[iccl - 1] = cl;
    conval[Constraint::RollRate.index() - 1] = whx;
    conval[Constraint::PitchRate.index() - 1] = why;
    conval[Constraint::YawRate.index() - 1] = whz;
    icon[Variable::Alpha.index() - 1] = iccl;
    icon[Variable::RollRate.index() - 1] = Constraint::RollRate.index();
    icon[Variable::PitchRate.index() - 1] = Constraint::PitchRate.index();
    icon[Variable::YawRate.index() - 1] = Constraint::YawRate.index();
}
