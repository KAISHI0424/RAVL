//! The base run case's trims a sweep drops (T2354, T2362): shared by
//! `volar sweep --dry-run` and the Python `volar.sweep_points`.

use std::path::Path;

use volar_io::run::names::RunNames;
use volar_io::run::read::{RunTables, read_run_bytes};
use volar_io::run::tables::{IVTOT, Variable};
use volar_io::sweep::SweepFile;

/// The variables run case `case` (from 1) of the `.run` file `run` trims
/// (driven by another constraint), named as `volar runcases --json`'s
/// `trim` names them, with the control names of the `.avl` file `avl`
/// (cut to 12 bytes, as AVL keeps them); empty when either file does not
/// read or load, AVL would stop on the run file, or it has no such case.
pub fn case_trims(avl: &Path, run: &Path, case: usize) -> Vec<String> {
    let (Ok(avl_bytes), Ok(run_bytes)) = (std::fs::read(avl), std::fs::read(run)) else {
        return Vec::new();
    };
    let dir = avl.parent().unwrap_or(Path::new(""));
    let Ok(file) = volar_geom::input::load_avl_bytes(&avl_bytes, dir) else {
        return Vec::new();
    };
    let controls = file.control_name_bytes();
    let mut tables = RunTables::zeroed(controls.len());
    let report = read_run_bytes(&run_bytes, &RunNames::new(&controls), &mut tables);
    if report.error.is_some() || case == 0 || case > tables.nrun {
        return Vec::new();
    }
    let text = |b: &[u8], latin1: bool| {
        let end = b.iter().rposition(|&c| c != b' ').map_or(0, |e| e + 1);
        volar_io::run::lines::text_of(&b[..end], latin1)
    };
    tables
        .trimmed_variables(case - 1)
        .into_iter()
        .map(|k| {
            if k < IVTOT {
                text(&Variable::ALL[k].name(), false)
            } else {
                let b = controls[k - IVTOT];
                text(&b[..b.len().min(12)], report.latin1)
            }
        })
        .collect()
}

/// The swept paths whose trim in the base run case (the sweep's `case`,
/// default 1, of the run file `run` read with the model `model`) the
/// sweep drops, each with the note the VS Code editor gives it (T2352):
/// `(path, message)`.
pub fn dropped_trims(sweep: &SweepFile, model: &Path, run: &Path) -> Vec<(String, String)> {
    let case = sweep.case.unwrap_or(1);
    let trims = case_trims(model, run, case);
    sweep
        .parameters
        .iter()
        .filter(|p| {
            trims
                .iter()
                .any(|v| volar_io::sweep::sets_variable(&p.path, v))
        })
        .map(|p| {
            let name = &p.path;
            (
                name.clone(),
                format!(
                    "Run case {case} trims {name}; at each point the sweep sets {name} directly instead, so that trim is dropped."
                ),
            )
        })
        .collect()
}
