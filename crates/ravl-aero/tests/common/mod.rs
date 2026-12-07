//! Helpers shared by the tests that solve a run case at the state AVL
//! printed in the header of its FT or ST output.
#![allow(dead_code)]

use ravl_aero::{
    AxisOptions, OperatingPoint, Solution, SolveError, references, session_body_reference,
    solve_with_body_setup,
};
use ravl_geom::Vec3;
use ravl_geom::mesh::Mesh;
use ravl_io::case::{Case, RunFile, load};
use ravl_io::run::tables::Parameter;
use ravl_testdata::{MrfFile, runs_dir, workspace_root};

pub const DTR: f64 = std::f64::consts::PI / 180.0;

/// A sample's files and its lattice.
pub fn load_case(name: &str) -> (Case, Mesh) {
    let dir = runs_dir();
    let path = dir.join(format!("{name}.avl"));
    let case = load(&path).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap_or_else(|e| panic!("{name}: {e}"));
    (case, mesh)
}

/// The state an FT or ST output of run case `ir` (from 0) was written
/// at, from its header lines: the angles, the rates (printed with the
/// standard axes' signs), the Mach number, the reference point and the
/// deflections. `CDo` is not printed, so it comes from the run case.
pub fn printed_point(case: &Case, out: &MrfFile, ir: usize, what: &str) -> OperatingPoint {
    let s = |k: &str| out.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}"));
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    assert!(
        out.text.iter().any(|l| l.contains("Standard axis")),
        "{what}: AVL's default axes"
    );
    OperatingPoint {
        alpha: s("Alpha") * DTR,
        beta: s("Beta") * DTR,
        wrot: Vec3::new(
            dir * s("pb/2V") * 2.0 / refs.bref,
            s("qc/2V") * 2.0 / refs.cref,
            dir * s("rb/2V") * 2.0 / refs.bref,
        ),
        delcon: out.controls.iter().map(|c| c.1).collect(),
        mach: s("Mach"),
        xyz_ref: [s("Xref"), s("Yref"), s("Zref")],
        cdref: match &case.run {
            RunFile::Read { tables, .. } => tables.parval[ir][Parameter::Cd0 as usize],
            _ => case.avl.header.cdp_used(),
        },
    }
}

/// The solve of run case `ir` (from 0) at `p`: as the reference session
/// made it (`session` true: the bodies keep the setup of the session's
/// first case, see `ravl_aero::body_setup_reference`), or as a fresh run
/// of that case alone.
pub fn solved(
    case: &Case,
    mesh: &Mesh,
    p: &OperatingPoint,
    ir: usize,
    session: bool,
) -> Result<Solution, SolveError> {
    let body_ref = if session {
        session_body_reference(&case.run, &case.avl.header, ir).expect("the run case exists")
    } else {
        p.xyz_ref
    };
    solve_with_body_setup(&case.avl, mesh, p, &vec![0.0; mesh.n_designs], body_ref)
}

/// The numbers of an FT output (and of the head of an ST output) by the
/// name they have in the file: the
/// first [`N_STATE`] describe the state, the rest are results.
pub const FT_NAMES: [&str; 30] = [
    "Sref", "Cref", "Bref", "Xref", "Yref", "Zref", "Alpha", "pb/2V", "p'b/2V", "Beta", "qc/2V",
    "Mach", "rb/2V", "r'b/2V", "CXtot", "Cltot", "Cl'tot", "CYtot", "Cmtot", "CZtot", "Cntot",
    "Cn'tot", "CLtot", "CDtot", "CDvis", "CDind", "CLff", "CDff", "CYff", "e",
];
pub const N_STATE: usize = 14;

/// What the `FT` output prints for a solution, in [`FT_NAMES`] order.
pub fn ft_values(case: &Case, p: &OperatingPoint, s: &Solution) -> [f64; 30] {
    let refs = references(&case.avl.header);
    let dir = AxisOptions::default().dir();
    let (ca, sa) = (p.alpha.cos(), p.alpha.sin());
    let w = p.wrot;
    let (cf, cm) = (s.totals.loads.cf, s.totals.loads.cm);
    let ff = s.far_field.value;
    [
        refs.sref,
        refs.cref,
        refs.bref,
        p.xyz_ref[0],
        p.xyz_ref[1],
        p.xyz_ref[2],
        p.alpha / DTR,
        dir * w.x * refs.bref / 2.0,
        dir * (w.x * ca + w.z * sa) * refs.bref / 2.0,
        p.beta / DTR,
        w.y * refs.cref / 2.0,
        p.mach,
        dir * w.z * refs.bref / 2.0,
        dir * (w.z * ca - w.x * sa) * refs.bref / 2.0,
        dir * cf.x,
        dir * cm.x,
        dir * (cm.x * ca + cm.z * sa),
        cf.y,
        cm.y,
        dir * cf.z,
        dir * cm.z,
        dir * (cm.z * ca - cm.x * sa),
        s.totals.loads.cl,
        s.totals.loads.cd,
        s.totals.cdv,
        s.totals.loads.cd - s.totals.cdv,
        ff.cl,
        ff.cd,
        ff.cy,
        ff.spanef,
    ]
}

pub fn printed(ft: &MrfFile, what: &str) -> [f64; 30] {
    FT_NAMES.map(|k| ft.scalar(k).unwrap_or_else(|| panic!("{what}: no {k}")))
}

/// The untrimmed reference cases of `tests/data/untrimmed-cases.txt`
/// (T089): (sample, run case from 1).
pub fn untrimmed_cases() -> Vec<(String, usize)> {
    let list =
        std::fs::read_to_string(workspace_root().join("tests/data/untrimmed-cases.txt")).unwrap();
    list.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let (head, _) = l.split_once(':').unwrap();
            let (name, ir) = head.split_once(' ').unwrap();
            (name.to_string(), ir.parse().unwrap())
        })
        .collect()
}
