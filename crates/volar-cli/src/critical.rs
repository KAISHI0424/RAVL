//! Korn's critical Mach number of every strip of a solved case, as `volar
//! solve --critical-mach` (T1338) and the Python module's
//! `volar.solve(critical_mach=True)` (T2677) give it.

use std::path::Path;

use serde_json::{Value, json};
use volar_aero::compress::{
    StripCritical, state_critical_rows, strip_critical_machs, strip_thickness_ratios,
};
use volar_aero::{OperatingPoint, Solution};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;

use crate::modes_json::number;
use crate::strip_polars::strip_runs;

/// T1045 (plan C3): how far below a strip's critical Mach number the
/// solve's Mach number starts the "drag rise is near" warning.
pub const CRITICAL_BAND: f64 = 0.05;

/// The strips (from 1) whose critical Mach number `mach` passes
/// (`mach > mcr`), and those in the band below it
/// (`mcr - CRITICAL_BAND < mach <= mcr`), from every strip's `critical`.
#[must_use]
pub fn critical_bands(critical: &[f64], mach: f64) -> (Vec<usize>, Vec<usize>) {
    let mut past = Vec::new();
    let mut near = Vec::new();
    for (j, &m) in critical.iter().enumerate() {
        if mach > m {
            past.push(j + 1);
        } else if mach > m - CRITICAL_BAND {
            near.push(j + 1);
        }
    }
    (past, near)
}

/// `--karman-tsien` (T1344, T1045): what to say when `mach` passes some
/// strips' critical Mach number (`critical`, one per strip), and when it
/// lies within [`CRITICAL_BAND`] below others' ([`critical_bands`]).
#[must_use]
pub fn critical_notes(critical: &[f64], mach: f64) -> Vec<String> {
    let (past, near) = critical_bands(critical, mach);
    let mut notes = Vec::new();
    if !past.is_empty() {
        notes.push(format!(
            "Mach {mach} passes Korn's critical Mach on {} (the Karman-Tsien rule no longer holds there)",
            strip_runs(&past)
        ));
    }
    if !near.is_empty() {
        notes.push(format!(
            "Mach {mach} is within {CRITICAL_BAND} of Korn's critical Mach on {} (drag rise is near)",
            strip_runs(&near)
        ));
    }
    notes
}

/// Every strip's critical Mach number at the solved state, from its cl in
/// the spanloading, its thickness ratio (the airfoils read beside
/// `avl_path`) and quarter-chord sweep, with the technology factor
/// `kappa`.
///
/// # Errors
/// The first section whose shape can't be built, as a message.
pub fn strip_criticals(
    (file, mesh, avl_path): (&AvlFile, &Mesh, &Path),
    point: &OperatingPoint,
    solution: &Solution,
    kappa: f64,
) -> Result<Vec<StripCritical>, String> {
    let t = thickness_ratios(file, avl_path)?;
    Ok(state_critical_rows(mesh, point, solution, &t, kappa))
}

/// Every strip's critical Mach number at the trimmed state of a dynamics
/// case `cs` (T1385, T2705), from its `strip_cl`, and the state's Mach
/// number; `None` for a case without strip cl, one trimmed without section
/// polars.
///
/// # Errors
/// As [`strip_criticals`].
pub fn case_criticals(
    (file, mesh, avl_path): (&AvlFile, &Mesh, &Path),
    cs: &crate::dynamics::CaseSystem,
    kappa: f64,
) -> Result<Option<(Vec<f64>, f64)>, String> {
    let Some((cl, mach)) = &cs.strip_cl else {
        return Ok(None);
    };
    let t = thickness_ratios(file, avl_path)
        .map_err(|e| format!("run case {} of {}: {e}", cs.case, avl_path.display()))?;
    Ok(Some((strip_critical_machs(mesh, cl, &t, kappa), *mach)))
}

/// Every strip's thickness ratio, the airfoils read beside `avl_path`.
///
/// # Errors
/// As [`strip_criticals`].
pub fn thickness_ratios(file: &AvlFile, avl_path: &Path) -> Result<Vec<f64>, String> {
    strip_thickness_ratios(file, avl_path.parent().unwrap_or(Path::new("")))
}

/// `t_c`, `sweep` (degrees) and `mcr` in each strip of `case`, an object of
/// [`crate::solve_json::solve_json`], from the mesh's `rows`.
pub fn add_strips_json(case: &mut Value, rows: &[StripCritical]) {
    let strips = case["surfaces"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .filter_map(|s| s["strips"].as_array_mut())
        .flatten();
    for strip in strips {
        let r = strip["number"]
            .as_u64()
            .and_then(|n| rows.get(usize::try_from(n).ok()?.checked_sub(1)?));
        if let Some(r) = r {
            strip["t_c"] = number(r.thickness_ratio);
            strip["sweep"] = number(r.sweep.to_degrees());
            strip["mcr"] = number(r.mach);
        }
    }
}

/// `critical_mach_strips` and `near_critical_strips` of `case`: the strips
/// `mach` passes and those in the band below ([`critical_bands`]).
pub fn add_lists_json(case: &mut Value, rows: &[StripCritical], mach: f64) {
    let machs: Vec<f64> = rows.iter().map(|r| r.mach).collect();
    let (past, near) = critical_bands(&machs, mach);
    case["critical_mach_strips"] = json!(past);
    case["near_critical_strips"] = json!(near);
}
