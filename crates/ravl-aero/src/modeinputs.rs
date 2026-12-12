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
