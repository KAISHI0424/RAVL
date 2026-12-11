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

/// The RAVL line before a MODE listing whose system has the rate terms
/// (T1065).
pub const RATE_TERMS_NOTE: &str =
    " RAVL: the system includes the alpha-dot and beta-dot terms (lagged wake)\n";

impl OperSolver {
    /// RAVL's own (T1065): `system` with the alpha-dot and beta-dot terms
    /// at `point` ([`crate::lag::rate_terms`] with the setup the last
    /// `EXEC` used, or a new one when it no longer serves the state).
    fn with_rate_terms(
        &self,
        system: &ravl_dyn::sysmat::StateSpace,
        inp: &ravl_dyn::sysmat::SysInputs,
        point: &crate::exec::OperatingPoint,
    ) -> Result<ravl_dyn::sysmat::StateSpace, String> {
        let fresh;
        let prep = match &self.last_setup {
            Some(a) if a.serves(point) => a.as_ref(),
            _ => {
                fresh = crate::exec::Prepared::new(
                    &self.case.avl,
                    &self.mesh,
                    point.mach,
                    point.xyz_ref,
                    point.xyz_ref,
                )
                .map_err(|e| format!("RAVL: no rate terms: {e}"))?;
                &fresh
            }
        };
        let terms = crate::lag::rate_terms(prep, &self.case.avl, &self.mesh, point, &self.deldes)
            .map_err(|e| format!("RAVL: no rate terms: {e}"))?;
        ravl_dyn::lagterms::with_rate_terms(system, inp, &terms)
            .map_err(|e| format!("RAVL: no rate terms: {e}"))
    }
}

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
        let (point, solution) = match r {
            Ok(t) => {
                store_converged(
                    &t,
                    &references(&self.case.avl.header),
                    &mut tables.parval[ir - 1],
                );
                follow(self, tables, None);
                (t.point, t.solution)
            }
            Err(e @ (TrimError::TooLarge { .. } | TrimError::NotConverged { .. })) => {
                let p = e.point().expect("a failed trim carries its state");
                let s = solve(&self.case.avl, &self.mesh, p, &self.deldes)
                    .map_err(|e| format!("{e:?}"))?;
                (p.clone(), s)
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
        // APPMAT keeps SYSMAT's own RSYS rows, without the rate terms.
        self.rsys = system.r;
        let system = if self.rate_terms {
            out.push_str(RATE_TERMS_NOTE);
            self.with_rate_terms(&system, &inp, &point)?
        } else {
            system
        };
        eigenmodes(&system.a, inp.parval[ip::VEE], inp.bref, inp.unitl).map_err(|e| e.0)
    }
}
