//! Applying the mass file to run cases, as AVL's `MSET` command does it
//! (`MASPUT`, task T058).
//!
//! `MSET i` copies the session's mass properties (`RMASS0`, `RINER0`,
//! `XYZMASS0`, `GEE0`, `RHO0`) into the parameters of run case `i`, or of
//! every run case for `i = 0`. Without a mass file these are `MASINI`'s
//! defaults: mass 1, unit inertia, CG at the origin, `g` and `rho` 1.

use std::ops::RangeInclusive;

use super::read::RunTables;
use super::tables::Parameter;
use crate::mass::MassFile;

/// The mass properties `MASPUT` copies (AVL's `RMASS0`, `RINER0`,
/// `XYZMASS0`, `UNITL`, `GEE0`, `RHO0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassValues {
    /// `RMASS0`: total mass.
    pub mass: f64,
    /// `RINER0`: the inertia tensor, moments on the diagonal and negated
    /// products off it.
    pub inertia: [[f64; 3]; 3],
    /// `XYZMASS0`: the CG, in the mass file's named length unit.
    pub cg: [f64; 3],
    /// `UNITL`: the `Lunit` value (the CG goes into the run case in `Lunit`).
    pub length_unit: f64,
    /// `GEE0`.
    pub gravity: f64,
    /// `RHO0`.
    pub density: f64,
}

impl Default for MassValues {
    /// `MASINI`'s values, used when there is no mass file.
    // Ported from AVL 3.52 amass.f: MASINI
    fn default() -> Self {
        Self {
            mass: 1.0,
            inertia: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            cg: [0.0; 3],
            length_unit: 1.0,
            gravity: 1.0,
            density: 1.0,
        }
    }
}

impl MassValues {
    /// The values after `MASGET` read `file`, or `MASINI`'s without one.
    ///
    /// A file whose masses add up to zero gets what AVL computes from its
    /// division by zero: an infinite or NaN CG (the sign of `sum m x`) and
    /// NaN inertias.
    pub fn from_file(file: Option<&MassFile>) -> Self {
        let Some(f) = file else {
            return Self::default();
        };
        let unitl = f.length_unit.value;
        let (mass, inertia, cg) = match f.properties() {
            Some(p) => (p.mass, p.tensor(), p.cg),
            None => {
                // sum_m is zero: xcg = sum_mx / sum_m, and every inertia
                // has a term sum_m * (a CG product), which is 0 * inf or
                // 0 * NaN. The sums start at +0, as AVL's do (Rust's
                // `sum` starts at -0).
                let sum_m = f.items.iter().fold(0.0, |s, i| s + i.mass);
                let mut cg = [0.0; 3];
                for (k, c) in cg.iter_mut().enumerate() {
                    let sum_mx = f.items.iter().fold(0.0, |s, i| s + i.mass * i.xyz[k]);
                    *c = sum_mx / sum_m * unitl;
                }
                (sum_m * f.mass_unit.value, [[f64::NAN; 3]; 3], cg)
            }
        };
        Self {
            mass,
            inertia,
            cg,
            length_unit: unitl,
            gravity: f.gravity.value,
            density: f.density.value,
        }
    }
}

/// The run cases `MSET i` changes when `NRUN` cases exist: all of them for
/// `i = 0`, else case `i`; `None` when AVL refuses (`i` outside 1 to
/// `NRUN`, or no run case at all).
pub fn mset_cases(i: i64, nrun: usize) -> Option<RangeInclusive<usize>> {
    let (ir1, ir2) = if i == 0 { (1, nrun as i64) } else { (i, i) };
    (1..=nrun as i64)
        .contains(&ir1)
        .then_some(ir1 as usize..=ir2 as usize)
}

/// Store the mass properties `m` in run cases `cases` (1-based).
// Ported from AVL 3.52 amass.f: MASPUT
pub fn put_mass(tables: &mut RunTables, cases: RangeInclusive<usize>, m: &MassValues) {
    for ir in cases {
        let p = &mut tables.parval[ir - 1];
        let mut set = |k: Parameter, v: f64| p[k as usize] = v;
        set(Parameter::Mass, m.mass);
        set(Parameter::Ixx, m.inertia[0][0]);
        set(Parameter::Iyy, m.inertia[1][1]);
        set(Parameter::Izz, m.inertia[2][2]);
        set(Parameter::Ixy, m.inertia[0][1]);
        set(Parameter::Iyz, m.inertia[1][2]);
        set(Parameter::Izx, m.inertia[2][0]);
        set(Parameter::Gravity, m.gravity);
        set(Parameter::Density, m.density);
        set(Parameter::XCg, m.cg[0] / m.length_unit);
        set(Parameter::YCg, m.cg[1] / m.length_unit);
        set(Parameter::ZCg, m.cg[2] / m.length_unit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mset_case_ranges() {
        assert_eq!(mset_cases(0, 3), Some(1..=3));
        assert_eq!(mset_cases(2, 3), Some(2..=2));
        assert_eq!(mset_cases(3, 3), Some(3..=3));
        assert_eq!(mset_cases(4, 3), None);
        assert_eq!(mset_cases(-1, 3), None);
        assert_eq!(mset_cases(0, 0), None);
        assert_eq!(mset_cases(1, 0), None);
    }

    #[test]
    fn defaults_are_masini() {
        let m = MassValues::from_file(None);
        assert_eq!(m, MassValues::default());
        let mut t = RunTables::zeroed(0);
        t.nrun = 2;
        t.parval[0] = [7.0; super::super::tables::IPTOT];
        put_mass(&mut t, 1..=1, &m);
        let p = t.parval[0];
        assert_eq!(p[Parameter::Mass as usize], 1.0);
        assert_eq!(p[Parameter::Ixx as usize], 1.0);
        assert_eq!(p[Parameter::Ixy as usize], 0.0);
        assert_eq!(p[Parameter::XCg as usize], 0.0);
        assert_eq!(p[Parameter::Alpha as usize], 7.0);
        assert_eq!(p[Parameter::Mach as usize], 7.0);
        assert_eq!(t.parval[1], [0.0; super::super::tables::IPTOT]);
    }
}
