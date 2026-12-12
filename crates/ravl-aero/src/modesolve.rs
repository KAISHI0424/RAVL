//! MODE's `N` and `C` commands on OPER's solver: [`ravl_dyn::modemenu::ModeSolver`]
//! for [`OperSolver`], so `mode_session` trims each run case as AVL does
//! (10 `EXEC` iterations from the session's state), builds `SYSMAT`'s or
//! `APPMAT`'s system at the state `EXEC` left and computes its eigenmodes.

use crate::exec::{AxisOptions, TrimError, case_constraints, references, solve, store_converged};
use crate::modeanim::MODE_ITERATIONS;
use crate::modeinputs::sys_inputs;
use crate::operx::{OperSolver, exec_with_text, follow};
use ravl_dyn::eigen::{Mode, eigenmodes};
use ravl_dyn::listing::sys_text;
use ravl_dyn::modemenu::ModeSolver;
use ravl_dyn::sysmat::{StateSpace, SysInputs, appmat, ip, refusal_text, sysmat};
use ravl_io::run::read::RunTables;
use ravl_io::run::tables::IVTOT;

impl ModeSolver for OperSolver {
    fn n_variables(&self) -> usize {
        IVTOT + self.mesh.n_controls
    }

    // Ported from AVL 3.52 amode.f: MODE (commands N and C: EXEC, SYSMAT or APPMAT, EIGSOL)
    fn eigenmodes(
        &mut self,
        tables: &mut RunTables,
        ir: usize,
        approximate: bool,
        out: &mut String,
    ) -> Result<Vec<Mode>, String> {
        let (system, inp) = trimmed_system(self, tables, ir, approximate, out)?;
        eigenmodes(&system.a, inp.parval[ip::VEE], inp.bref, inp.unitl).map_err(|e| e.0)
    }

    // Ported from AVL 3.52 amode.f: MODE (commands S and SC: state from PARVAL, EXEC, SYSMAT or APPMAT, SYSSHO)
    fn system_text(
        &mut self,
        tables: &mut RunTables,
        ir: usize,
        approximate: bool,
        out: &mut String,
    ) -> Result<String, String> {
        let p = &tables.parval[ir - 1];
        let h = &self.case.avl.header;
        let dtr = std::f64::consts::PI / 180.0;
        self.session.set_flight_state(
            p[ip::ALFA] * dtr,
            p[ip::BETA] * dtr,
            [
                p[ip::ROTX] * 2.0 / h.bref,
                p[ip::ROTX + 1] * 2.0 / h.cref,
                p[ip::ROTX + 2] * 2.0 / h.bref,
            ],
        );
        let (system, _) = trimmed_system(self, tables, ir, approximate, out)?;
        let controls = self.case.avl.control_name_bytes();
        Ok(sys_text(&system.a, &system.b, &controls))
    }
}

/// MODE's trim and system on run case `ir` (from 1): `EXEC` with MODE's
/// 10 iterations from the session's state (its text to `out`, the
/// converged values stored in the run case), then `SYSMAT` or `APPMAT`
/// at the state `EXEC` left (also when it did not converge), keeping
/// `RSYS`.
fn trimmed_system(
    s: &mut OperSolver,
    tables: &mut RunTables,
    ir: usize,
    approximate: bool,
    out: &mut String,
) -> Result<(StateSpace, SysInputs), String> {
    follow(s, tables, None);
    s.last = None;
    let run = case_constraints(&s.case.run, &s.case.avl.header, s.mesh.n_controls, ir - 1)
        .map_err(|e| e.to_string())?;
    let mut text = Vec::new();
    let r = exec_with_text(s, &run, MODE_ITERATIONS, AxisOptions::default(), &mut text);
    out.push_str(&String::from_utf8_lossy(&text));
    // MODE builds the system whether EXEC converged or not.
    let solution = match r {
        Ok(t) => {
            store_converged(
                &t,
                &references(&s.case.avl.header),
                &mut tables.parval[ir - 1],
            );
            follow(s, tables, None);
            t.solution
        }
        Err(e @ (TrimError::TooLarge { .. } | TrimError::NotConverged { .. })) => {
            let p = e.point().expect("a failed trim carries its state");
            solve(&s.case.avl, &s.mesh, p, &s.deldes).map_err(|e| format!("{e:?}"))?
        }
        Err(e) => return Err(format!("{e}")),
    };
    let unitl = s.case.mass.as_ref().map_or(1.0, |m| m.length_unit.value);
    let inp = sys_inputs(
        &s.case.avl,
        &s.mesh,
        tables.parval[ir - 1],
        unitl,
        &solution,
    );
    let system = if approximate {
        appmat(&inp, s.rsys)
    } else {
        sysmat(&inp)
    }
    .map_err(|m| refusal_text(ir - 1, &m))?;
    s.rsys = system.r;
    Ok((system, inp))
}
