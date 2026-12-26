//! SYSMAT's inputs from a trimmed run case (MODE's `N` and `S` commands
//! pass AVL's common blocks to `SYSMAT`; VOLAR passes this struct).

use crate::exec::{Solution, references};
use volar_dyn::SysInputs;
use volar_geom::Vec3;
use volar_geom::apparent::ApparentMass;
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;
use volar_io::run::read::RunTables;
use volar_io::run::tables::IPTOT;

/// SYSMAT's inputs for a run case solved (usually trimmed) to `solution`: the run case's
/// parameters `parval` (`PARVAL`), the mass file's length unit `unitl`
/// (`UNITL`), the references of `file`, the apparent mass of `mesh` in
/// that unit, the trimmed flow and its total forces with their unit and
/// control sensitivities. Without a mass file (`unitl` `None`) the unit is
/// 1 and there is no apparent mass, as in AVL
/// ([`ApparentMass::at_start_up`], T3130).
// Ported from AVL 3.52 amode.f: SYSMAT (the common-block values it reads)
#[must_use]
pub fn sys_inputs(
    file: &AvlFile,
    mesh: &Mesh,
    parval: [f64; IPTOT],
    unitl: impl Into<Option<f64>>,
    solution: &Solution,
) -> SysInputs {
    let unitl = unitl.into();
    let app = ApparentMass::at_start_up(mesh, unitl);
    let unitl = unitl.unwrap_or(1.0);
    let refs = references(&file.header);
    let t = &solution.totals;
    let f = &solution.flow;
    let v = |x: Vec3| [x.x, x.y, x.z];
    SysInputs {
        parval,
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
        cftot_u: std::array::from_fn(|k| v(t.derivs.u[k].cf)),
        cmtot_u: std::array::from_fn(|k| v(t.derivs.u[k].cm)),
        cftot_d: t.derivs.d.iter().map(|d| v(d.cf)).collect(),
        cmtot_d: t.derivs.d.iter().map(|d| v(d.cm)).collect(),
    }
}

/// AVL's run cases after start-up for a loaded case with `n_controls`
/// controls: the run tables when the `.run` file was read, or the one
/// case `RUNINI` sets up when it was missing or AVL gave up on it
/// (`RunFile::Missing`, `RunFile::ReadError`): every variable on its own
/// constraint, all values zero, the title ` -unnamed-`, the `.avl` file's
/// Mach number, reference point (as the CG) and `CDp`, and the mass
/// file's mass, inertia, gravity and density as `MASGET` left them
/// (`MASINI`'s units without a mass file; start-up calls no `MASPUT`, so
/// the CG stays the reference point). OPER's and MODE's sessions start
/// from these.
// Ported from AVL 3.52 avl.f: RUNINI (start-up, after MASGET)
#[must_use]
pub fn startup_tables(case: &volar_io::case::Case, n_controls: usize) -> RunTables {
    use volar_io::case::RunFile;
    use volar_io::run::mass::MassValues;
    use volar_io::run::tables::{CaseDefaults, ICTOT, RunCase, Slot};
    if let RunFile::Read { tables, .. } = &case.run {
        return tables.clone();
    }
    let h = &case.avl.header;
    let m = MassValues::from_file(case.mass.as_ref());
    let d = CaseDefaults {
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cd_ref: h.cdp_used(),
        gravity: m.gravity,
        density: m.density,
        mass: m.mass,
        inertia: m.inertia,
        visc: [0.0; 4],
    };
    let rc = RunCase::initial(n_controls, &d);
    let mut t = RunTables::zeroed(n_controls);
    t.nrun = 1;
    t.icon[0] = rc
        .constraints
        .iter()
        .map(|c| match c {
            Slot::Fixed(c) => c.index(),
            Slot::Control(n) => ICTOT + n,
        })
        .collect();
    t.conval[0] = rc.constraint_values;
    t.parval[0] = rc.parameters;
    t.titles[0] = Some(rc.title);
    t
}

/// Run case `ir`'s parameters (`PARVAL`, `ir` from 0) as AVL holds them
/// after start-up ([`startup_tables`]): the run tables' when the `.run`
/// file was read, else `RUNINI`'s one case with the mass file's values.
///
/// # Errors
/// [`crate::exec::DirectError::NoSuchCase`] past the cases read (one
/// case without a run file).
pub fn case_parameters(
    case: &volar_io::case::Case,
    ir: usize,
) -> Result<[f64; IPTOT], crate::exec::DirectError> {
    use volar_io::case::RunFile;
    let nrun = match &case.run {
        RunFile::Read { tables, .. } => tables.nrun,
        RunFile::Missing | RunFile::ReadError { .. } => 1,
    };
    if ir >= nrun {
        return Err(crate::exec::DirectError::NoSuchCase { case: ir, nrun });
    }
    if let RunFile::Read { tables, .. } = &case.run {
        return Ok(tables.parval[ir]);
    }
    // Controls do not change the parameters.
    Ok(startup_tables(case, 0).parval[0])
}

/// [`sys_inputs`] for run case `ir` of a loaded case: its parameters
/// from [`case_parameters`] (so also for a case without a `.run` file)
/// and the mass file's length unit (without a mass file 1, and no apparent
/// mass).
///
/// # Errors
/// As [`case_parameters`].
pub fn case_sys_inputs(
    case: &volar_io::case::Case,
    mesh: &Mesh,
    ir: usize,
    solution: &Solution,
) -> Result<SysInputs, crate::exec::DirectError> {
    let parval = case_parameters(case, ir)?;
    let unitl = case.mass.as_ref().map(|m| m.length_unit.value);
    Ok(sys_inputs(&case.avl, mesh, parval, unitl, solution))
}
