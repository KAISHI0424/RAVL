//! The rows of `volar locus` (T882, moved from the binary's locus.rs so that
//! the Python module gives the same, T3036): the eigenvalues of a run case's
//! system over a sweep of the flight speed or the mass.

use volar_dyn::lagterms::with_rate_terms;
use volar_dyn::locus::{
    LocusError, LocusRow, inputs_locus_with, level_speed_inputs, mass_inputs, sweep_inputs,
};
use volar_dyn::sysmat::{SysInputs, appmat, ip, sysmat};

use crate::dynamics::CaseSystem;

/// What the locus sweeps, and its values.
#[derive(Debug, Clone)]
pub enum Swept {
    /// The flight speed at the case's density.
    Speed(Vec<f64>),
    /// The flight speed in level flight.
    LevelSpeed(Vec<f64>),
    /// The mass, with the inertias scaled.
    Mass(Vec<f64>),
}

impl Swept {
    /// The parameter's name in the table.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Speed(_) | Self::LevelSpeed(_) => "velocity",
            Self::Mass(_) => "mass",
        }
    }
}

/// The locus of the case `cs` (built by SYSMAT, with its rate terms if it has
/// any) of the run file `run_name` over `swept`. With `approximate` (T949)
/// each row's system is APPMAT's, Etkin's approximate expressions, with the
/// residuals SYSMAT gives at the case. The rate terms of each row (T1109) are
/// those of the case's trimmed state at the row's speed, density and mass.
///
/// # Errors
/// The first row that gets no eigenvalues, by its value and why.
pub fn locus_rows(
    cs: &CaseSystem,
    run_name: &str,
    swept: &Swept,
    approximate: bool,
) -> Result<Vec<LocusRow>, String> {
    let (inputs, r) = (&cs.inputs, cs.system.r);
    let rows = match swept {
        Swept::Speed(s) => Ok(sweep_inputs(inputs, ip::VEE, s)),
        Swept::LevelSpeed(s) => level_speed_inputs(inputs, s),
        Swept::Mass(s) => Ok(mass_inputs(inputs, s)),
    };
    let singular = std::cell::Cell::new(None);
    let rows = rows.and_then(|rows| {
        let build = |p: &SysInputs| {
            let system = if approximate { appmat(p, r) } else { sysmat(p) }?;
            match &cs.rate_terms {
                Some(t) => with_rate_terms(&system, p, t).map_err(|e| {
                    singular.set(Some(e));
                    Vec::new()
                }),
                None => Ok(system),
            }
        };
        inputs_locus_with(&rows, build)
    });
    rows.map_err(|e| {
        let head = format!("run case {} of {run_name}", cs.case);
        match (e, singular.get()) {
            (LocusError::Refused(value, _), Some(e)) => {
                format!("{head}: {} {value}: no rate terms: {e}", swept.label())
            }
            (e, _) => format!("{head}: {e}"),
        }
    })
}
