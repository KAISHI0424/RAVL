//! SYSMAT's inputs from a trimmed run case (MODE's `N` and `S` commands
//! pass AVL's common blocks to `SYSMAT`; RAVL passes this struct).

use crate::exec::{Solution, references};
use ravl_dyn::SysInputs;
use ravl_geom::Vec3;
use ravl_geom::apparent::apparent_mass;
use ravl_geom::mesh::Mesh;
use ravl_io::avl::AvlFile;
use ravl_io::run::tables::IPTOT;

/// SYSMAT's inputs for a run case solved (usually trimmed) to `solution`: the run case's
/// parameters `parval` (`PARVAL`), the mass file's length unit `unitl`
/// (`UNITL`), the references of `file`, the apparent mass of `mesh` in
/// that unit, the trimmed flow and its total forces with their unit and
/// control sensitivities.
// Ported from AVL 3.52 amode.f: SYSMAT (the common-block values it reads)
#[must_use]
pub fn sys_inputs(
    file: &AvlFile,
    mesh: &Mesh,
    parval: [f64; IPTOT],
    unitl: f64,
    solution: &Solution,
) -> SysInputs {
    let app = apparent_mass(mesh, unitl);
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

/// Run case `ir`'s parameters (`PARVAL`, `ir` from 0) as AVL holds them
/// after start-up: the run tables' when the `.run` file was read, or the
/// one case `RUNINI` sets up when it was missing or AVL gave up on it
/// (`RunFile::Missing`, `RunFile::ReadError`): the `.avl` file's Mach
/// number, reference point (as the CG) and `CDp`, and the mass file's
/// mass, inertia, gravity and density as `MASGET` left them (`MASINI`'s
/// units without a mass file; start-up calls no `MASPUT`, so the CG stays
/// the reference point).
///
/// # Errors
/// [`crate::exec::DirectError::NoSuchCase`] past the cases read (one
/// case without a run file).
// Ported from AVL 3.52 avl.f: RUNINI (start-up, after MASGET)
pub fn case_parameters(
    case: &ravl_io::case::Case,
    ir: usize,
) -> Result<[f64; IPTOT], crate::exec::DirectError> {
    use ravl_io::case::RunFile;
    use ravl_io::run::mass::MassValues;
    use ravl_io::run::tables::{CaseDefaults, RunCase};
    match &case.run {
        RunFile::Read { tables, .. } => {
            if ir >= tables.nrun {
                return Err(crate::exec::DirectError::NoSuchCase {
                    case: ir,
                    nrun: tables.nrun,
                });
            }
            Ok(tables.parval[ir])
        }
        RunFile::Missing | RunFile::ReadError { .. } => {
            if ir >= 1 {
                return Err(crate::exec::DirectError::NoSuchCase { case: ir, nrun: 1 });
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
            // Controls do not change the parameters.
            Ok(RunCase::initial(0, &d).parameters)
        }
    }
}

/// [`sys_inputs`] for run case `ir` of a loaded case: its parameters
/// from [`case_parameters`] (so also for a case without a `.run` file)
/// and the mass file's length unit (1 without a mass file).
///
/// # Errors
/// As [`case_parameters`].
pub fn case_sys_inputs(
    case: &ravl_io::case::Case,
    mesh: &Mesh,
    ir: usize,
    solution: &Solution,
) -> Result<SysInputs, crate::exec::DirectError> {
    let parval = case_parameters(case, ir)?;
    let unitl = case.mass.as_ref().map_or(1.0, |m| m.length_unit.value);
    Ok(sys_inputs(&case.avl, mesh, parval, unitl, solution))
}
