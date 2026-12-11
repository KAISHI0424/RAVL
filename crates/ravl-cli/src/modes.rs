//! `ravl modes FILE.avl [--case N|all]` (task T847): the eigenvalues of
//! each run case's dynamics, as AVL's eigenvalue file (`eig.txt`, the MODE
//! menu's `W` command) holds them.
//!
//! The run cases are trimmed as AVL's session does before it writes that
//! file: OPER's `X` for every case in order, then MODE's `N` (EXEC with 10
//! iterations per case), each case starting from the state the previous
//! one left. SYSMAT takes the trimmed solution, the run case's parameters,
//! the mass file's `Lunit` and the apparent mass; its eigenvalues are
//! printed per run case, sorted by real part (and the positive imaginary
//! part of a pair first), since the order of an eigenvalue solver is its
//! own.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use ravl_aero::{AxisOptions, Session, TRIM_ITERATIONS, case_constraints, references};
use ravl_cli::cli::CaseArg;
use ravl_dyn::sysmat::ip;
use ravl_dyn::{Eigenvalue, SysInputs, eig_file, eigenvalues, run_check, sysmat};
use ravl_geom::apparent::apparent_mass;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{RunFile, companion_path};

use crate::check::{error_text, warning_lines};
use crate::solve::{number, run_file};

/// MODE's `EXEC` iterations (`NITER = 10` in MODE's `N` command).
const MODE_ITERATIONS: usize = 10;

/// Runs `ravl modes`: the eigenvalue file on stdout, warnings and errors
/// on stderr. Exit code 1 when the files can't be read or are refused,
/// when the run case doesn't exist, or when any run case asked for gets
/// no eigenvalues (its trim fails, it is ill-posed, or its mass or
/// inertia is zero).
///
/// With `json` (task T912) the eigenvalues are one JSON object on stdout
/// instead (see `docs/cli-json.md`), and a run case that gets none is
/// listed under `skipped` with the reason instead of on stderr.
///
/// With `eig` (task T913) the eigenvalue file is also written there, as
/// the MODE menu's `W` command writes it.
///
/// With `quiet` (task T916) the `.avl` and `.run` files' warnings are left
/// out.
pub fn run(path: &Path, case: CaseArg, json: bool, eig: Option<&Path>, quiet: bool) -> ExitCode {
    let name = path.display().to_string();
    let fail = |msg: String| {
        eprintln!("ravl modes: {msg}");
        ExitCode::FAILURE
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => return fail(format!("can't read {name}: {e}")),
    };
    let dir = path.parent().unwrap_or(Path::new(""));
    let latin1 = ravl_io::text::decode(&bytes).latin1;
    let file = match ravl_geom::input::load_avl_bytes(&bytes, dir) {
        Ok(f) => f,
        Err(e) => {
            let _ = std::io::stderr()
                .lock()
                .write_all(&error_text(&name, &bytes, latin1, &e));
            return ExitCode::FAILURE;
        }
    };
    if !quiet {
        let _ = std::io::stderr()
            .lock()
            .write_all(&warning_lines(&name, &file, latin1));
    }
    let run = match run_file(
        &companion_path(path, "run"),
        &file.control_name_bytes(),
        quiet,
    ) {
        Ok(r) => r,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::FAILURE;
        }
    };
    let run_name = companion_path(path, "run").display().to_string();
    let RunFile::Read { tables, .. } = &run else {
        return fail(format!(
            "{run_name}: can't be read; the eigenvalues need its run cases (mass, \
             inertia, velocity)"
        ));
    };
    let n = tables.nrun;
    if n == 0 {
        return fail(format!("{run_name} holds no run cases"));
    }
    let wanted: Vec<usize> = match case {
        CaseArg::All => (1..=n).collect(),
        CaseArg::One(k) => vec![k],
        CaseArg::List(ks) => ks,
    };
    if let Some(k) = wanted.iter().find(|&&k| k > n) {
        return fail(format!(
            "{run_name} has {n} run case{}, not {k}",
            if n == 1 { "" } else { "s" }
        ));
    }
    let mesh = match Mesh::from_avl(&file, dir, latin1) {
        Ok(m) => m,
        Err(e) => return fail(format!("can't build the vortex lattice of {name}: {e}")),
    };
    // AVL's UNITL: the mass file's Lunit, 1 without a mass file.
    let mass_path = companion_path(path, "mass");
    let unitl = ravl_io::mass::read_mass_file(&mass_path)
        .map(|m| m.length_unit.value)
        .unwrap_or(1.0);
    let app = apparent_mass(&mesh, unitl);
    let refs = references(&file.header);
    let deldes = vec![0.0; mesh.n_designs];
    let axes = AxisOptions::default();
    let mut session = Session::new();
    let mut exec = |ir: usize, niter: usize| {
        let c = case_constraints(&run, &file.header, mesh.n_controls, ir)
            .map_err(|e| format!("{run_name}: {e}"))?;
        session
            .exec(&file, &mesh, &c, &deldes, niter, axes)
            .map_err(|e| {
                format!(
                    "run case {} of {run_name}: {}",
                    ir + 1,
                    e.to_string().trim_end()
                )
            })
    };
    // OPER's X for every case, then MODE's N. A case whose X fails
    // leaves the session where EXEC stopped, as in AVL; only MODE's own
    // EXEC decides whether the case gets eigenvalues.
    for ir in 0..n {
        let _ = exec(ir, TRIM_ITERATIONS);
    }
    let mut runs: Vec<(usize, Vec<Eigenvalue>)> = Vec::new();
    // The state of each case in `runs` (alpha and beta in degrees, the
    // velocity and mass parameters), for `--json`.
    let mut states: Vec<serde_json::Value> = Vec::new();
    // Why a case asked for got no eigenvalues: its stderr lines (after
    // `ravl modes: `), in order.
    let mut skipped: Vec<(usize, Vec<String>)> = Vec::new();
    for (ir, parval) in tables.parval.iter().enumerate().take(n) {
        let c = match case_constraints(&run, &file.header, mesh.n_controls, ir) {
            Ok(c) => c,
            Err(e) => return fail(format!("{run_name}: {e}")),
        };
        let k = ir + 1;
        let asked = wanted.contains(&k);
        if !run_check(&c.icon) {
            // MODE's N skips an ill-posed case without trimming it.
            if asked {
                skipped.push((
                    k,
                    vec![format!("skipped ill-posed run case {k} of {run_name}")],
                ));
            }
            continue;
        }
        let trimmed = match exec(ir, MODE_ITERATIONS) {
            Ok(t) => t,
            Err(e) => {
                if asked {
                    skipped.push((k, vec![e]));
                }
                continue;
            }
        };
        if !asked {
            continue;
        }
        let t = &trimmed.solution.totals;
        let f = &trimmed.solution.flow;
        let v = |x: ravl_geom::Vec3| [x.x, x.y, x.z];
        let inputs = SysInputs {
            parval: *parval,
            unitl,
            sref: refs.sref,
            cref: refs.cref,
            bref: refs.bref,
            amass: app.mass,
            ainer: app.inertia,
            vinf: v(f.vinf),
            wrot: v(f.wrot),
            cftot: v(t.loads.cf),
            cmtot: v(t.loads.cm),
            cftot_u: std::array::from_fn(|u| v(t.derivs.u[u].cf)),
            cmtot_u: std::array::from_fn(|u| v(t.derivs.u[u].cm)),
            cftot_d: t.derivs.d.iter().map(|d| v(d.cf)).collect(),
            cmtot_d: t.derivs.d.iter().map(|d| v(d.cm)).collect(),
        };
        let system = match sysmat(&inputs) {
            Ok(s) => s,
            Err(missing) => {
                let mut lines: Vec<String> = missing
                    .iter()
                    .map(|m| format!("run case {k} of {run_name}: {}", m.message()))
                    .collect();
                lines.push(format!("eigenmodes not computed for run case {k}"));
                skipped.push((k, lines));
                continue;
            }
        };
        match eigenvalues(&system.a, inputs.parval[ip::VEE], refs.bref, unitl) {
            Ok(mut values) => {
                values.sort_by(|a, b| a.re.total_cmp(&b.re).then(b.im.total_cmp(&a.im)));
                runs.push((k, values));
                let deg = 180.0 / std::f64::consts::PI;
                states.push(serde_json::json!({
                    "alpha": number(trimmed.point.alpha * deg),
                    "beta": number(trimmed.point.beta * deg),
                    "velocity": number(inputs.parval[ip::VEE]),
                    "mass": number(inputs.parval[ip::MASS]),
                }));
            }
            Err(e) => {
                skipped.push((k, vec![format!("run case {k} of {run_name}: {}", e.0)]));
            }
        }
    }
    let failed = !skipped.is_empty();
    let eig_text = eig_file(&file.header.title, &runs);
    if let Some(eig) = eig
        && let Err(e) = std::fs::write(eig, &eig_text)
    {
        return fail(format!("can't write {}: {e}", eig.display()));
    }
    let out = if json {
        let cases: Vec<serde_json::Value> = runs
            .iter()
            .zip(states)
            .map(|((k, values), state)| {
                let eig: Vec<serde_json::Value> = values
                    .iter()
                    .map(|e| serde_json::json!({"re": number(e.re), "im": number(e.im)}))
                    .collect();
                serde_json::json!({"case": k, "state": state, "eigenvalues": eig})
            })
            .collect();
        let skipped: Vec<serde_json::Value> = skipped
            .iter()
            .map(|(k, lines)| serde_json::json!({"case": k, "message": lines[0]}))
            .collect();
        let v = serde_json::json!({
            "file": name,
            "run": run_name,
            "cases": cases,
            "skipped": skipped,
        });
        format!("{v}\n")
    } else {
        for (_, lines) in &skipped {
            for l in lines {
                eprintln!("ravl modes: {l}");
            }
        }
        eig_text
    };
    if write!(std::io::stdout().lock(), "{out}").is_err() || failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
