//! OPER's `X` command: execute the current run case in a solver session
//! and print what AVL prints (the setup messages when the influence
//! matrices are built, the trim steps, and the default outputs the `O`
//! menu's print flags choose).

use std::sync::Arc;

use crate::exec::{
    AxisOptions, Session, TRIM_ITERATIONS, TrimError, Trimmed, case_constraints, references,
    store_converged, trim_listing,
};
use crate::listings::{Listing, SolvedState};
use crate::options::OperOptions;
use crate::refmenu::References;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile};
use ravl_io::run::read::{RunGetReport, RunTables};

/// What `X` solves with: the configuration (a copy whose run cases and
/// reference quantities follow the OPER session), its mesh, and the
/// session state `EXEC` keeps between cases.
#[derive(Debug)]
pub struct OperSolver {
    /// The case `X` solves; its run file is replaced by OPER's run cases
    /// at each `X`.
    pub case: Case,
    /// The vortex lattice of `case`.
    pub mesh: Mesh,
    /// `ALFA`, `BETA`, `WROT`, `DELCON` and the kept setup.
    pub session: Session,
    /// The last solution and its axes while it is valid (`LSOL`): the
    /// listing commands print it.
    pub last: Option<(Trimmed, AxisOptions)>,
    /// `DELDES`: the design-variable changes OPER's `DE` sets and `X`
    /// solves with (zeroed by `I`).
    pub deldes: Vec<f64>,
}

impl OperSolver {
    /// A fresh session on `case` and its mesh.
    #[must_use]
    pub fn new(case: Case, mesh: Mesh) -> Self {
        let deldes = vec![0.0; mesh.n_designs];
        Self {
            case,
            mesh,
            session: Session::new(),
            last: None,
            deldes,
        }
    }
}

/// The lines `SETUP` prints when it builds the influence matrices
/// (`LAIC`, `LSRD`, `LVEL` false).
pub const SETUP_MESSAGES: &str = "  Building normalwash AIC matrix...
  Factoring normalwash AIC matrix...
  Building source+doublet strength AIC matrix...
  Building source+doublet velocity AIC matrix...
  Building bound-vortex velocity matrix...
";

/// Give the solver's case OPER's run cases (and `RE`'s reference
/// quantities).
fn follow(s: &mut OperSolver, tables: &RunTables, refs: Option<&References>) {
    let report = match &s.case.run {
        RunFile::Read { report, .. } => report.clone(),
        _ => RunGetReport {
            messages: Vec::new(),
            warnings: Vec::new(),
            error: None,
            latin1: false,
        },
    };
    s.case.run = RunFile::Read {
        tables: tables.clone(),
        report,
    };
    if let Some(r) = refs {
        let h = &mut s.case.avl.header;
        h.sref = r.sref;
        h.cref = r.cref;
        h.bref = r.bref;
    }
}

/// OPER's `X` on run case `irun` (from 1): the reference point and `CDo`
/// from the run case, `EXEC` from the state the session holds, the
/// converged values stored in the run case (label 191), then `OUTTOT`,
/// `OUTSURF`, `OUTSTRP`, `OUTELE` and `OUTHINGE` as the print flags say
/// (AVL's defaults without `options`: the totals only). The setup
/// messages print whenever the session builds a new setup (AVL prints
/// only the parts it rebuilds; RAVL rebuilds them all).
///
/// # Errors
/// The trim's [`TrimError`] (AVL prints its message, or goes on with
/// NaN, and shows the prompt; RAVL stops the replay there).
// Ported from AVL 3.52 aoper.f: OPER (command X)
pub fn execute(
    s: &mut OperSolver,
    tables: &mut RunTables,
    irun: usize,
    options: Option<&OperOptions>,
    refs: Option<&References>,
    out: &mut Vec<u8>,
) -> Result<Trimmed, TrimError> {
    execute_case(s, tables, irun, irun, options, refs, out)
}

/// OPER's `XX`: every run case in order as the next case of the session.
/// A case whose variables share a constraint prints
/// `ravl_geom::input::shared_constraint_message` and is skipped; the
/// others go through `EXEC` and print what [`execute`] prints. AVL quirk
/// kept: the outputs show OPER's current run case `irun`'s title and
/// values (`RTITLE(IRUN)`), not the executed case's.
///
/// # Errors
/// The first case's [`TrimError`] that fails (AVL prints the message and
/// goes on; RAVL stops the replay there).
// Ported from AVL 3.52 aoper.f: OPER (command XX)
pub fn execute_all(
    s: &mut OperSolver,
    tables: &mut RunTables,
    irun: usize,
    options: Option<&OperOptions>,
    refs: Option<&References>,
    out: &mut Vec<u8>,
) -> Result<(), TrimError> {
    let nv = ravl_io::run::tables::IVTOT + s.mesh.n_controls;
    for ir in 1..=tables.nrun {
        let icon = &tables.icon[ir - 1];
        if !ravl_geom::input::shared_constraints(&icon[..nv.min(icon.len())]).is_empty() {
            out.extend_from_slice(ravl_geom::input::shared_constraint_message(ir).as_bytes());
            continue;
        }
        execute_case(s, tables, ir, irun, options, refs, out)?;
    }
    Ok(())
}

/// `EXEC` on run case `ir` and the outputs, which show run case `shown`.
fn execute_case(
    s: &mut OperSolver,
    tables: &mut RunTables,
    ir: usize,
    shown: usize,
    options: Option<&OperOptions>,
    refs: Option<&References>,
    out: &mut Vec<u8>,
) -> Result<Trimmed, TrimError> {
    let irun = ir;
    follow(s, tables, refs);
    s.last = None;
    let axes = options.map_or_else(AxisOptions::default, OperOptions::axis_options);
    let run = case_constraints(&s.case.run, &s.case.avl.header, s.mesh.n_controls, irun - 1)
        .map_err(TrimError::Constraint)?;
    let before = s.session.kept_setup();
    let t = s
        .session
        .exec(&s.case.avl, &s.mesh, &run, &s.deldes, TRIM_ITERATIONS, axes)?;
    let after = s.session.kept_setup();
    let built = match (&before, &after) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        _ => true,
    };
    if built {
        out.extend_from_slice(SETUP_MESSAGES.as_bytes());
    }
    out.push(b'\n');
    out.extend(trim_listing(&s.case.avl.control_name_bytes(), &t.steps));
    let r = references(&s.case.avl.header);
    store_converged(&t, &r, &mut tables.parval[irun - 1]);
    follow(s, tables, refs);
    let default = [true, false, false, false];
    let (print, hinges) = options.map_or((default, false), |o| (o.print, o.print_hinges));
    for (on, l) in print
        .iter()
        .zip([Listing::Ft, Listing::Fn, Listing::Fs, Listing::Fe])
        .chain(std::iter::once((&hinges, Listing::Hm)))
    {
        if *on {
            out.extend(solved_text(s, &t, shown, axes, l).into_bytes());
        }
    }
    s.last = Some((t.clone(), axes));
    Ok(t)
}

fn solved_state<'a>(
    s: &'a OperSolver,
    t: &'a Trimmed,
    irun: usize,
    axes: AxisOptions,
) -> SolvedState<'a> {
    SolvedState {
        case: &s.case,
        mesh: &s.mesh,
        point: &t.point,
        solution: &t.solution,
        run_case: irun - 1,
        axes,
    }
}

fn solved_text(s: &OperSolver, t: &Trimmed, irun: usize, axes: AxisOptions, l: Listing) -> String {
    solved_state(s, t, irun, axes).text(l)
}

/// The listing a command of OPER prints for the last solution (`LSOL`),
/// with run case `irun`'s title and values; `None` when there is none
/// ("* Execute flow calculation first!").
#[must_use]
pub fn last_listing(
    s: &mut OperSolver,
    tables: &RunTables,
    irun: usize,
    refs: Option<&References>,
    which: Listing,
) -> Option<String> {
    last_listing_as(s, tables, irun, refs, which, false)
}

/// [`last_listing`], or with `mrf` (OPER's `USEMRF` after its `MRF`
/// command) the listing's machine-readable file where AVL has one (`FSB`
/// stays text).
#[must_use]
pub fn last_listing_as(
    s: &mut OperSolver,
    tables: &RunTables,
    irun: usize,
    refs: Option<&References>,
    which: Listing,
    mrf: bool,
) -> Option<String> {
    let (t, axes) = s.last.clone()?;
    follow(s, tables, refs);
    let state = solved_state(s, &t, irun, axes);
    Some(if mrf && which.has_mrf() {
        state.mrf(which).expect("has an MRF file")
    } else {
        state.text(which)
    })
}
