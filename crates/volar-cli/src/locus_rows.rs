//! The rows of `volar locus` (T882, moved from the binary's locus.rs so that
//! the Python module gives the same, T3036): the eigenvalues of a run case's
//! system over a sweep of the flight speed or the mass.

use volar_dyn::lagterms::with_rate_terms;
use volar_dyn::locus::{
    LocusError, LocusRow, inputs_locus, inputs_locus_with, level_speed_inputs, mass_inputs,
    sweep_inputs,
};
use volar_dyn::sysmat::{SysInputs, appmat, ip, sysmat};

use crate::dynamics::{CaseSystem, Loaded, polar_row_systems};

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

/// The inputs of each row of a locus of the case `cs` over `swept`: its own
/// with the row's speed (and density) or mass.
fn row_inputs(cs: &CaseSystem, swept: &Swept) -> Result<Vec<(f64, SysInputs)>, LocusError> {
    match swept {
        Swept::Speed(s) => Ok(sweep_inputs(&cs.inputs, ip::VEE, s)),
        Swept::LevelSpeed(s) => level_speed_inputs(&cs.inputs, s),
        Swept::Mass(s) => Ok(mass_inputs(&cs.inputs, s)),
    }
}

/// The locus of the case `cs` of `l`, trimmed with `polars`, over the speeds
/// of `swept`, each row trimmed again with them at its own speed and density
/// (T1297, [`polar_row_systems`]), and those rows' cases.
///
/// # Errors
/// [`polar_row_systems`]' message, or as [`locus_rows`].
pub fn trimmed_locus_rows(
    l: &Loaded,
    cs: &CaseSystem,
    swept: &Swept,
    polars: (
        &volar_aero::polar::SpanPolars,
        volar_aero::polar::UnitScales,
    ),
) -> Result<(Vec<LocusRow>, Vec<CaseSystem>), String> {
    let head = |e: LocusError| format!("run case {} of {}: {e}", cs.case, l.run_name);
    let rows = row_inputs(cs, swept).map_err(head)?;
    let trimmed = polar_row_systems(l, cs.case, &rows, polars)?;
    let inputs: Vec<(f64, SysInputs)> = trimmed
        .iter()
        .map(|(v, t)| (*v, t.inputs.clone()))
        .collect();
    let rows = inputs_locus(&inputs).map_err(head)?;
    Ok((rows, trimmed.into_iter().map(|(_, t)| *t).collect()))
}

/// What each row's own trim of [`trimmed_locus_rows`] read of the polars:
/// `volar locus --trim-each --json`'s `trims`, an object per row with
/// `clamped` and `re_range`, and `cdw` with wave drag.
#[must_use]
pub fn trims_json(trims: &[CaseSystem]) -> serde_json::Value {
    let of = |cs: &CaseSystem| {
        let mut row = serde_json::json!({});
        if let Some(c) = &cs.clamped {
            crate::strip_polars::add_state_json(&mut row, c, &cs.re_range);
        }
        if let Some(cdw) = cs.cdw {
            row["cdw"] = crate::modes_json::number(cdw);
        }
        row
    };
    trims.iter().map(of).collect()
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
    let r = cs.system.r;
    let rows = row_inputs(cs, swept);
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
