//! MODE's `N` and `C` commands on OPER's solver: [`ravl_dyn::modemenu::ModeSolver`]
//! for [`OperSolver`], so `mode_session` trims each run case as AVL does
//! (10 `EXEC` iterations from the session's state), builds `SYSMAT`'s or
//! `APPMAT`'s system at the state `EXEC` left and computes its eigenmodes.

use crate::exec::{AxisOptions, TrimError, case_constraints, references, solve, store_converged};
use crate::modeanim::MODE_ITERATIONS;
use crate::modeinputs::sys_inputs;
use crate::operx::{OperSolver, exec_with_text, follow};
use ravl_dyn::eigen::{Mode, eigenmodes};
use ravl_dyn::modemenu::ModeSolver;
use ravl_dyn::sysmat::{appmat, ip, refusal_text, sysmat};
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
        follow(self, tables, None);
        self.last = None;
        let run = case_constraints(
            &self.case.run,
            &self.case.avl.header,
            self.mesh.n_controls,
            ir - 1,
        )
        .map_err(|e| e.to_string())?;
        let mut text = Vec::new();
        let r = exec_with_text(
            self,
            &run,
            MODE_ITERATIONS,
            AxisOptions::default(),
            &mut text,
        );
        out.push_str(&String::from_utf8_lossy(&text));
        // MODE builds the system whether EXEC converged or not.
        let solution = match r {
            Ok(t) => {
                store_converged(
                    &t,
                    &references(&self.case.avl.header),
                    &mut tables.parval[ir - 1],
                );
                follow(self, tables, None);
                t.solution
            }
            Err(e @ (TrimError::TooLarge { .. } | TrimError::NotConverged { .. })) => {
                let p = e.point().expect("a failed trim carries its state");
                let deldes = vec![0.0; self.mesh.n_designs];
                solve(&self.case.avl, &self.mesh, p, &deldes).map_err(|e| format!("{e:?}"))?
            }
            Err(e) => return Err(format!("{e}")),
        };
        let unitl = self.case.mass.as_ref().map_or(1.0, |m| m.length_unit.value);
        let inp = sys_inputs(
            &self.case.avl,
            &self.mesh,
            tables.parval[ir - 1],
            unitl,
            &solution,
        );
        let system = if approximate {
            appmat(&inp, self.rsys)
        } else {
            sysmat(&inp)
        }
        .map_err(|m| refusal_text(ir - 1, &m))?;
        self.rsys = system.r;
        eigenmodes(&system.a, inp.parval[ip::VEE], inp.bref, inp.unitl).map_err(|e| e.0)
    }
}
