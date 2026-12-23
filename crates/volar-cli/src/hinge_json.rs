//! The per-case JSON of `volar hinge --json` (T736; T2635 moved it from
//! the binary's solve.rs): a solved run case's hinge moments, so the
//! Python module's `hinge_moments` gives the same JSON.

use serde_json::{Value, json};
use volar_aero::exec::{OperatingPoint, Solution};
use volar_aero::{HingeRow, hinge_moment_dimensional, references};
use volar_io::avl::AvlFile;
use volar_io::case::RunFile;
use volar_io::run::tables::Parameter;

use crate::modes_json::number;

/// One HM line per control: its name, hinge moment and deflection.
pub fn hinge_rows<'a>(
    names: &[&'a str],
    solution: &Solution,
    point: &OperatingPoint,
) -> Vec<HingeRow<'a>> {
    names
        .iter()
        .zip(&solution.hinges)
        .zip(&point.delcon)
        .map(|((n, h), d)| HingeRow {
            name: n,
            chinge: h.value,
            deflection: *d,
        })
        .collect()
}

/// Run case `case`'s (from 1) density and velocity, which scale the HM
/// table's moments (RUNINI's 1 and 0 without a run file).
pub fn density_velocity(run: &RunFile, case: usize) -> (f64, f64) {
    match run {
        RunFile::Read { tables, .. } => (
            tables.parval[case - 1][Parameter::Density as usize],
            tables.parval[case - 1][Parameter::Velocity as usize],
        ),
        _ => (1.0, 0.0),
    }
}

/// `volar hinge --json`'s object of run case `case` (from 1) of `file`
/// solved at `point`: AVL's HM table at full precision; `moment` is null
/// where AVL prints no moment column (density and velocity both 1).
pub fn hinge_json(
    file: &AvlFile,
    (density, velocity): (f64, f64),
    case: usize,
    point: &OperatingPoint,
    solution: &Solution,
) -> Value {
    let refs = references(&file.header);
    let names = file.control_names();
    let hinges: Vec<Value> = hinge_rows(&names, solution, point)
        .iter()
        .map(|r| {
            json!({
                "name": r.name,
                "chinge": number(r.chinge),
                "deflection": number(r.deflection),
                "moment": hinge_moment_dimensional(r.chinge, refs, density, velocity)
                    .map_or(Value::Null, number),
            })
        })
        .collect();
    json!({
        "case": case,
        "Sref": number(refs.sref),
        "Cref": number(refs.cref),
        "density": number(density),
        "velocity": number(velocity),
        "hinges": hinges,
    })
}
