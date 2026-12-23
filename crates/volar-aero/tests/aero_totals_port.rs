//! T088: AERO's configuration totals `CFTOT`, `CMTOT`, `CLTOT`, `CDTOT`,
//! `CYTOT`, `CDVTOT` and their unit, control and design sensitivities:
//! the `FTOT*` rows of `reference/outputs/<case>/solver.txt` on the six
//! solver samples and the two viscous ones, and the totals of AVL's FT
//! output (`ft-<n>.txt`) at all 22 of their run cases plus ellip.
//!
//! - From AVL's own surface and body rows (`FSURF*`, `FBODY`, `BTOTU`):
//!   bit for bit on every system (sums, doubling and the `CDREF` terms use
//!   only +, *, / and sqrt). testdes and the viscous samples have a y
//!   symmetry plane. The dumps have `CDREF = 0` (AVL sets it in EXEC from
//!   the run case); the FT states carry it (bd, supra, plane), with the
//!   run case's CG as `XYZREF` and its Mach (b737 at 0.7).
//! - The viscous drag `CDVTOT` from AVL's own circulation: bit for bit on
//!   Linux, elsewhere to 1e-10 (the polar terms use libm there).
//! - From VOLAR's own pipeline: to 1e-10 of each quantity's largest value.
//! - At the FT states (trimmed alpha, beta, rates, deflections as AVL
//!   printed them): CX, CY, CZ, Cl, Cm, Cn (body and stability axes), CL,
//!   CD, CDvis, CDind to 1e-10 of the state's largest total.
//! - The y symmetry plane doubles exactly and zeroes with `+0.0`; `CDREF`
//!   adds the drag of `CDREF*|V|^2` along V with its exact derivatives,
//!   except `CY`'s (AVL leaves `CYTOT_U` without it); surfaces outside the
//!   total loads add no viscous drag.

use proptest::prelude::*;
use volar_aero::{
    BodyForce, Derivs, Flow, Loads, LoadsDeriv, References, StabilityForce, Totals, VortexForce,
    VortexState, aero_totals, body_force, body_lines, body_strengths, body_velocities,
    control_unit_solutions, core_size, design_unit_solutions, gamsum, image_planes, normalwash_aic,
    prandtl_glauert, source_core, stability_force, strip_forces, strips_derivs, strips_viscous,
    surface_viscous_drag, surfaces_derivs, surfaces_loads, unit_solutions, velocity_matrices,
    velsum, vinfab, vortex_force, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{
    ForceRow, SOLVER_CASES, SolverDump, VISCOUS_CASES, reference_case, reference_solver, runs_dir,
};

type AvlFile = volar_io::avl::AvlFile;

fn load(case: &str) -> (AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

fn all_cases() -> Vec<&'static str> {
    SOLVER_CASES.into_iter().chain(VISCOUS_CASES).collect()
}

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn refs_of(file: &AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

fn deriv_of(r: &ForceRow) -> LoadsDeriv {
    LoadsDeriv {
        cf: v3(r.cf),
        cm: v3(r.cm),
        cl: r.cl,
        cd: r.cd,
        cy: r.cy,
    }
}

fn vals(d: &LoadsDeriv) -> [f64; 9] {
    [
        d.cf.x, d.cf.y, d.cf.z, d.cm.x, d.cm.y, d.cm.z, d.cl, d.cd, d.cy,
    ]
}

fn row_vals(r: &ForceRow) -> [f64; 9] {
    vals(&deriv_of(r))
}

fn loads_vals(l: &Loads) -> [f64; 9] {
    [
        l.cf.x, l.cf.y, l.cf.z, l.cm.x, l.cm.y, l.cm.z, l.cl, l.cd, l.cy,
    ]
}

const NAMES: [&str; 9] = ["CFX", "CFY", "CFZ", "CMX", "CMY", "CMZ", "CL", "CD", "CY"];

/// Every surface's loads and sensitivities as AVL's `FSURF*` rows give
/// them (alpha derivatives zero: not dumped, and not in `FTOT`).
fn avl_surfaces(d: &SolverDump) -> (Vec<Loads>, Vec<Derivs<LoadsDeriv>>) {
    let ns = d.surface_forces.len();
    let loads = d
        .surface_forces
        .iter()
        .map(|r| Loads {
            cf: v3(r.cf),
            cm: v3(r.cm),
            cl: r.cl,
            cd: r.cd,
            cy: r.cy,
            ..Loads::ZERO
        })
        .collect();
    let derivs = (0..ns)
        .map(|is| Derivs {
            u: std::array::from_fn(|n| deriv_of(&d.surface_u[n][is])),
            d: d.surface_d.iter().map(|x| deriv_of(&x[is])).collect(),
            g: d.surface_g.iter().map(|x| deriv_of(&x[is])).collect(),
        })
        .collect();
    (loads, derivs)
}

/// The bodies as AVL's `FBODY` rows give them; with one body, `BTOTU` is
/// that body's unit sensitivities.
fn avl_bodies(d: &SolverDump) -> Vec<BodyForce> {
    assert!(d.nbody <= 1, "BTOTU is one body's sensitivities");
    d.body_forces
        .iter()
        .map(|r| BodyForce {
            cf: v3(r.cf),
            cm: v3(r.cm),
            cl: r.cl,
            cd: r.cd,
            cy: r.cy,
            dcp: Vec::new(),
            u: std::array::from_fn(|n| deriv_of(&d.body_total_u[n])),
        })
        .collect()
}

/// A block of rows: name, ours, AVL's.
type Block = (&'static str, Vec<[f64; 9]>, Vec<[f64; 9]>);

/// Compares the totals with the `FTOT*` rows: bit for bit (`tol` None)
/// or to `tol` of each block's largest value of each quantity. Returns
/// the number of values compared. `with_cdv` also compares `CDVTOT`.
fn compare(case: &str, t: &Totals, d: &SolverDump, tol: Option<f64>, with_cdv: bool) -> usize {
    let total = d.total.unwrap_or_else(|| panic!("{case}: no FTOT row"));
    assert_eq!(d.total_u.len(), 6, "{case}");
    assert_eq!(t.derivs.d.len(), d.total_d.len(), "{case}: controls");
    assert_eq!(t.derivs.g.len(), d.total_g.len(), "{case}: designs");
    let blocks: Vec<Block> = vec![
        (
            "FTOT",
            vec![loads_vals(&t.loads)],
            vec![row_vals(&total.force)],
        ),
        (
            "FTOTU",
            t.derivs.u.iter().map(vals).collect(),
            d.total_u.iter().map(row_vals).collect(),
        ),
        (
            "FTOTD",
            t.derivs.d.iter().map(vals).collect(),
            d.total_d.iter().map(row_vals).collect(),
        ),
        (
            "FTOTG",
            t.derivs.g.iter().map(vals).collect(),
            d.total_g.iter().map(row_vals).collect(),
        ),
    ];
    let close = |got: f64, want: f64, peak: f64| match tol {
        None => got.to_bits() == want.to_bits(),
        Some(e) => (got - want).abs() <= e * peak,
    };
    let mut n = 0;
    for (block, ours, avl) in &blocks {
        for k in 0..9 {
            let peak = avl.iter().fold(0.0f64, |m, r| m.max(r[k].abs()));
            for (i, (x, y)) in ours.iter().zip(avl).enumerate() {
                assert!(
                    close(x[k], y[k], peak),
                    "{case}: {block} row {} {}: {:e} vs {:e}",
                    i + 1,
                    NAMES[k],
                    x[k],
                    y[k]
                );
                n += 1;
            }
        }
    }
    if with_cdv {
        assert!(
            close(t.cdv, total.cdv, total.cdv.abs()),
            "{case}: CDVTOT {:e} vs {:e}",
            t.cdv,
            total.cdv
        );
        n += 1;
    }
    n
}

/// AVL sets `CDREF` from the run case's `CDo` (`PARVAL(IPCD0)`, the
/// header's CDp by default) only in EXEC, which the solver dump never
/// calls: its totals have `CDREF = 0` even where the header has a CDp.
const DUMP_CDREF: f64 = 0.0;

fn has_viscous(m: &Mesh) -> bool {
    m.strips.iter().any(|s| s.viscous)
}

#[test]
fn from_avls_surface_and_body_rows_it_is_bit_for_bit() {
    let mut n = 0;
    let mut with_cdref = Vec::new();
    let mut mirrored = Vec::new();
    for case in all_cases() {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let (s, sd) = avl_surfaces(&d);
        assert_eq!(s.len(), m.surfaces.len(), "{case}");
        let iysym = image_planes(&file.header).iysym;
        let t = aero_totals(
            &m,
            &s,
            &sd,
            &vec![0.0; s.len()],
            &avl_bodies(&d),
            iysym,
            DUMP_CDREF,
            flow_of(&d).vinf,
        );
        // Without polars CDVTOT is CDREF's alone (zero in the dumps).
        n += compare(case, &t, &d, None, !has_viscous(&m));
        if file.header.cdp_used() != 0.0 {
            with_cdref.push(case);
        }
        if iysym == 1 {
            mirrored.push(case);
        }
    }
    assert_eq!(n, 80 * 9 + 6);
    // Their header CDp shows in the FT totals (see totals_of_avls_ft_output).
    assert_eq!(with_cdref, ["bd", "supra"]);
    assert_eq!(
        mirrored,
        ["testdes", "testcdcl-section", "testcdcl_surface"]
    );
}

/// Vortex forces from AVL's own GAM, GAM_U, WV and WV_U (every row is
/// dumped on the viscous samples: 80 vortices).
fn avl_vortex_forces(d: &SolverDump, m: &Mesh, xyzref: [f64; 3]) -> Vec<VortexForce> {
    assert!(d.nvor <= 100 && d.ncontrol == 0 && d.ndesign == 0);
    let flow = flow_of(d);
    let mut out = Vec::new();
    for s in &m.strips {
        for i in s.first_vortex..s.first_vortex + s.n_vortices {
            let st = VortexState {
                gam: d.gam_state[i].0,
                gam_u: d.gam_state[i].1,
                gam_d: &[],
                gam_g: &[],
                induced: v3(d.vel[i].1),
                induced_u: std::array::from_fn(|n| {
                    let r = &d.vel_u[n][i];
                    assert_eq!(r.0, i + 1);
                    v3(r.2)
                }),
                induced_d: &[],
                induced_g: &[],
            };
            out.push(vortex_force(&m.vortices[i], s.width, &flow, xyzref, &st));
        }
    }
    out
}

/// AERO from vortex forces: strips (with viscous drag), surfaces, bodies.
fn totals_from(
    file: &AvlFile,
    m: &Mesh,
    f: &[VortexForce],
    flow: &Flow,
    alpha: f64,
    bodies: &[BodyForce],
    cdref: f64,
) -> Totals {
    let r = file.header.xyz_ref;
    let refs = refs_of(file);
    let mut s = strip_forces(m, f, r);
    let mut sd = strips_derivs(m, f, r, alpha);
    let cdv = strips_viscous(m, &mut s, &mut sd, flow, r, alpha, true).unwrap();
    let st: Vec<StabilityForce> = s.iter().map(|x| stability_force(x.cf, alpha)).collect();
    aero_totals(
        m,
        &surfaces_loads(m, &s, &st, refs),
        &surfaces_derivs(m, &sd, refs),
        &surface_viscous_drag(m, &cdv, refs),
        bodies,
        image_planes(&file.header).iysym,
        cdref,
        flow.vinf,
    )
}

#[test]
fn viscous_drag_from_avls_circulation_is_bit_for_bit_on_linux() {
    for case in VISCOUS_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let alpha = d.state.unwrap().alpha;
        let f = avl_vortex_forces(&d, &m, file.header.xyz_ref);
        let t = totals_from(&file, &m, &f, &flow_of(&d), alpha, &[], DUMP_CDREF);
        let want = d.total.unwrap().cdv;
        assert!(want > 0.0, "{case}");
        if volar_testdata::GLIBC_MATH {
            assert_eq!(t.cdv.to_bits(), want.to_bits(), "{case}: {:e}", t.cdv);
        } else {
            assert!((t.cdv - want).abs() <= 1e-10 * want, "{case}");
        }
    }
}

/// VOLAR's whole chain at a flight state with the given deflections.
#[allow(clippy::too_many_arguments)]
fn pipeline(
    case: &str,
    file: &AvlFile,
    m: &Mesh,
    delcon: &[f64],
    deldes: &[f64],
    flow: &Flow,
    alpha: f64,
    cdref: f64,
) -> Totals {
    let mach = file.header.mach;
    let beta = prandtl_glauert(mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let has_bodies = !m.bodies.is_empty();
    let bodies_v = has_bodies.then_some(&bv);
    let wc = bodies_v.map(|b| b.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let circ = gamsum(&g0, &gd, &gg, delcon, deldes, flow);
    let mats = velocity_matrices(m, beta, &planes, &core);
    let vel = velsum(&mats, &circ, bodies_v, flow);
    let f = vortex_forces(m, &circ, &vel, flow, r);
    let lines = body_lines(m, beta, v3(r), planes.iysym);
    let bodies: Vec<BodyForce> = lines
        .iter()
        .zip(body_strengths(&lines, flow))
        .map(|(line, s)| {
            let src: Vec<f64> = s.iter().map(|x| x.source).collect();
            body_force(line, &src, beta, flow, alpha, r, refs_of(file))
        })
        .collect();
    totals_from(file, m, &f, flow, alpha, &bodies, cdref)
}

#[test]
fn from_volars_pipeline_it_is_avls() {
    let mut n = 0;
    for case in all_cases() {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let alpha = d.state.unwrap().alpha;
        let t = pipeline(
            case,
            &file,
            &m,
            &d.delcon,
            &d.deldes,
            &flow_of(&d),
            alpha,
            DUMP_CDREF,
        );
        n += compare(case, &t, &d, Some(1e-10), true);
    }
    assert_eq!(n, 80 * 9 + 8);
}

/// The `CDo` of run case `n` (0-based) of `<case>.run`, which AVL reads
/// with the `.avl` file; None without a run file. A plain scan: the
/// `.run` parser is tested elsewhere.
fn run_cdo(case: &str, n: usize) -> Option<f64> {
    let path = runs_dir().join(format!("{case}.run"));
    let text = std::fs::read_to_string(path).ok()?;
    let block = text.split(" Run case").nth(n + 1)?;
    let line = block.lines().find(|l| l.trim_start().starts_with("CDo"))?;
    let value = line.split('=').nth(1)?.split_whitespace().next()?;
    Some(value.parse().unwrap())
}

/// The totals line of an FT output (`DIR` = -1 for AVL's standard axes):
/// (name, value) for CXtot ... CDind.
fn ft_totals(t: &Totals, dir: f64, alpha: f64) -> Vec<(&'static str, f64)> {
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let (cf, cm) = (t.loads.cf, t.loads.cm);
    vec![
        ("CXtot", dir * cf.x),
        ("Cltot", dir * cm.x),
        ("Cl'tot", dir * (cm.x * ca + cm.z * sa)),
        ("CYtot", cf.y),
        ("Cmtot", cm.y),
        ("CZtot", dir * cf.z),
        ("Cntot", dir * cm.z),
        ("Cn'tot", dir * (cm.z * ca - cm.x * sa)),
        ("CLtot", t.loads.cl),
        ("CDtot", t.loads.cd),
        ("CDvis", t.cdv),
        ("CDind", t.loads.cd - t.cdv),
    ]
}

#[test]
fn totals_of_avls_ft_output() {
    let mut states = 0;
    let mut values = 0;
    let mut worst = 0.0f64;
    for case in all_cases().into_iter().chain(["ellip"]) {
        let (mut file, m) = load(case);
        let refs = refs_of(&file);
        for (n, t) in reference_case(case).unwrap().forces.iter().enumerate() {
            let s = |k: &str| {
                t.scalar(k)
                    .unwrap_or_else(|| panic!("{case} ft-{}: {k}", n + 1))
            };
            // EXEC re-solves at the run case's Mach (b737: 0.7, header 0.78).
            file.header.mach = s("Mach");
            let standard = t.text.iter().any(|l| l.contains("Standard axis"));
            assert!(standard, "{case} ft-{}: axes", n + 1);
            let dir = -1.0;
            let dtr = std::f64::consts::PI / 180.0;
            let alpha = s("Alpha") * dtr;
            let flow = Flow {
                vinf: vinfab(alpha, s("Beta") * dtr).v,
                wrot: Vec3::new(
                    dir * s("pb/2V") * 2.0 / refs.bref,
                    s("qc/2V") * 2.0 / refs.cref,
                    dir * s("rb/2V") * 2.0 / refs.bref,
                ),
            };
            let delcon: Vec<f64> = t.controls.iter().map(|c| c.1).collect();
            let deldes: Vec<f64> = t.designs.iter().map(|c| c.1).collect();
            assert_eq!(delcon.len(), m.n_controls, "{case}");
            assert_eq!(deldes.len(), m.n_designs, "{case}");
            // EXEC takes XYZREF from the run case's CG (printed) and
            // CDREF from its CDo (checked through CDvis).
            file.header.xyz_ref = [s("Xref"), s("Yref"), s("Zref")];
            let cdref = run_cdo(case, n).unwrap_or(file.header.cdp_used());
            let tot = pipeline(case, &file, &m, &delcon, &deldes, &flow, alpha, cdref);
            let ours = ft_totals(&tot, dir, alpha);
            let size = ours.iter().fold(1e-3f64, |a, (k, _)| a.max(s(k).abs()));
            for (k, got) in ours {
                let want = s(k);
                let err = (got - want).abs() / size;
                worst = worst.max(err);
                assert!(err <= 1e-10, "{case} ft-{}: {k} {got:e} vs {want:e}", n + 1);
                values += 1;
            }
            states += 1;
        }
    }
    assert_eq!(states, 23);
    assert_eq!(values, 23 * 12);
    eprintln!("worst FT total error: {worst:e} of the state's largest total");
}

/// A random surface load or sensitivity.
fn deriv(x: &[f64]) -> LoadsDeriv {
    LoadsDeriv {
        cf: Vec3::new(x[0], x[1], x[2]),
        cm: Vec3::new(x[3], x[4], x[5]),
        cl: x[6],
        cd: x[7],
        cy: x[8],
    }
}

fn mesh_of(case: &str) -> Mesh {
    load(case).1
}

fn random_inputs(m: &Mesh, x: &[f64]) -> (Vec<Loads>, Vec<Derivs<LoadsDeriv>>, Vec<f64>) {
    let mut it = x.iter().copied().cycle();
    let mut next = |k: usize| -> Vec<f64> { (0..k).map(|_| it.next().unwrap()).collect() };
    let ns = m.surfaces.len();
    let loads = (0..ns)
        .map(|_| {
            let v = next(12);
            Loads {
                cf: Vec3::new(v[0], v[1], v[2]),
                cm: Vec3::new(v[3], v[4], v[5]),
                cl: v[6],
                cd: v[7],
                cy: v[8],
                cl_a: v[9],
                cd_a: v[10],
                cy_a: v[11],
            }
        })
        .collect();
    let derivs = (0..ns)
        .map(|_| Derivs {
            u: std::array::from_fn(|_| deriv(&next(9))),
            d: (0..2).map(|_| deriv(&next(9))).collect(),
            g: vec![deriv(&next(9))],
        })
        .collect();
    let cdv = next(ns);
    (loads, derivs, cdv)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    /// IYSYM = 1 doubles the symmetric totals exactly and zeroes the
    /// antisymmetric ones with +0.0, sensitivities included.
    #[test]
    fn y_symmetry_doubles_and_zeroes(x in prop::collection::vec(-1e3f64..1e3, 97)) {
        let m = mesh_of("vanilla");
        let (s, d, c) = random_inputs(&m, &x);
        let v = Vec3::new(0.9, 0.0, 0.1);
        let one = aero_totals(&m, &s, &d, &c, &[], 0, 0.0, v);
        let two = aero_totals(&m, &s, &d, &c, &[], 1, 0.0, v);
        let l1 = one.loads;
        let l2 = two.loads;
        for (a, b) in [
            (l1.cf.x, l2.cf.x), (l1.cf.z, l2.cf.z), (l1.cm.y, l2.cm.y), (l1.cl, l2.cl),
            (l1.cd, l2.cd), (l1.cl_a, l2.cl_a), (l1.cd_a, l2.cd_a), (one.cdv, two.cdv),
        ] {
            prop_assert_eq!((2.0 * a).to_bits(), b.to_bits());
        }
        for z in [l2.cf.y, l2.cm.x, l2.cm.z, l2.cy] {
            prop_assert_eq!(z.to_bits(), 0.0f64.to_bits());
        }
        // AVL has no CYTOT_A total; the surface sum is kept as it is.
        prop_assert_eq!(l1.cy_a.to_bits(), l2.cy_a.to_bits());
        let all1 = one.derivs.u.iter().chain(&one.derivs.d).chain(&one.derivs.g);
        let all2 = two.derivs.u.iter().chain(&two.derivs.d).chain(&two.derivs.g);
        for (a, b) in all1.zip(all2) {
            let (a, b) = (vals(a), vals(b));
            for k in [0, 2, 4, 6, 7] {
                prop_assert_eq!((2.0 * a[k]).to_bits(), b[k].to_bits());
            }
            for k in [1, 3, 5, 8] {
                prop_assert_eq!(b[k].to_bits(), 0.0f64.to_bits());
            }
        }
    }

    /// CDREF alone (no surfaces count, no bodies) is a drag `CDREF*|V|^2`
    /// along V: CF = CDREF*V*|V| with derivative CDREF*(|V| I + V V'/|V|),
    /// CD = CDREF*|V|^2 with derivative 2*CDREF*V; CY gets CDREF*V(2)*|V|
    /// but no sensitivity (AVL), CL and the moments nothing.
    #[test]
    fn baseline_drag_is_drag_along_the_freestream(
        cdref in 1e-4f64..0.1,
        vx in -2.0f64..2.0, vy in -2.0f64..2.0, vz in -2.0f64..2.0,
        iysym in 0i32..2,
    ) {
        let v = [vx, vy, vz];
        let vsq = vx * vx + vy * vy + vz * vz;
        prop_assume!(vsq > 1e-6);
        let mut m = mesh_of("vanilla");
        for sf in &mut m.surfaces {
            sf.in_total_loads = false;
        }
        let x: Vec<f64> = (0..97).map(|i| f64::from(i) - 40.0).collect();
        let (s, d, c) = random_inputs(&m, &x);
        let t = aero_totals(&m, &s, &d, &c, &[], iysym, cdref, Vec3::new(vx, vy, vz));
        let vmag = vsq.sqrt();
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-15 * (1.0 + b.abs());
        let cf = [t.loads.cf.x, t.loads.cf.y, t.loads.cf.z];
        for l in 0..3 {
            prop_assert!(near(cf[l], cdref * v[l] * vmag));
            prop_assert!(near(t.derivs.u[l].cd, 2.0 * cdref * v[l]));
            let du = vals(&t.derivs.u[l]);
            for k in 0..3 {
                let want = cdref * (if k == l { vmag } else { 0.0 } + v[k] * v[l] / vmag);
                prop_assert!(near(du[k], want));
            }
            prop_assert_eq!(du[8], 0.0);
            prop_assert_eq!(&du[3..7], &[0.0; 4][..]);
        }
        for u in &t.derivs.u[3..] {
            prop_assert_eq!(vals(u), [0.0; 9]);
        }
        prop_assert!(near(t.loads.cd, cdref * vsq));
        prop_assert!(near(t.cdv, cdref * vsq));
        prop_assert!(near(t.loads.cy, cdref * vy * vmag));
        prop_assert_eq!(t.loads.cl, 0.0);
        prop_assert_eq!([t.loads.cm.x, t.loads.cm.y, t.loads.cm.z], [0.0; 3]);
        // The drag is along V: CF is parallel to V with |CF| = CD.
        let cfmag = (cf[0] * cf[0] + cf[1] * cf[1] + cf[2] * cf[2]).sqrt();
        prop_assert!(near(cfmag, t.loads.cd));
    }
}

#[test]
fn viscous_drag_counts_only_loaded_surfaces() {
    let mut m = mesh_of("vanilla");
    let n = m.strips.len();
    let cdv: Vec<f64> = (0..n).map(|j| 1e-3 * (j as f64 + 1.0)).collect();
    let refs = References {
        sref: 9.0,
        cref: 0.9,
        bref: 10.0,
    };
    let per = surface_viscous_drag(&m, &cdv, refs);
    assert_eq!(per.len(), m.surfaces.len());
    for (sf, c) in m.surfaces.iter().zip(&per) {
        let mut want = 0.0;
        let k = sf.first_strip..sf.first_strip + sf.n_span;
        for (s, c) in m.strips[k.clone()].iter().zip(&cdv[k]) {
            want += c * (s.chord * s.width / refs.sref);
        }
        assert_eq!(c.to_bits(), want.to_bits());
        assert!(*c > 0.0);
    }
    let x = vec![0.0; 97];
    let (s, d, _) = random_inputs(&m, &x);
    let v = Vec3::new(1.0, 0.0, 0.0);
    let all = aero_totals(&m, &s, &d, &per, &[], 0, 0.0, v).cdv;
    assert_eq!(all.to_bits(), per.iter().sum::<f64>().to_bits());
    m.surfaces[1].in_total_loads = false;
    let some = aero_totals(&m, &s, &d, &per, &[], 0, 0.0, v).cdv;
    let want: f64 = per
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != 1)
        .map(|(_, c)| c)
        .sum();
    assert_eq!(some.to_bits(), want.to_bits());
    assert!(some < all);
}

#[test]
fn bodies_add_on_top_of_the_surfaces() {
    let d = reference_solver("bd").unwrap();
    let (file, m) = load("bd");
    let (s, sd) = avl_surfaces(&d);
    let b = avl_bodies(&d);
    assert_eq!(b.len(), 1);
    let c = vec![0.0; s.len()];
    let v = flow_of(&d).vinf;
    let iysym = image_planes(&file.header).iysym;
    let without = aero_totals(&m, &s, &sd, &c, &[], iysym, 0.0, v);
    let with = aero_totals(&m, &s, &sd, &c, &b, iysym, 0.0, v);
    let (w0, w1) = (loads_vals(&without.loads), loads_vals(&with.loads));
    let bv = [
        b[0].cf.x, b[0].cf.y, b[0].cf.z, b[0].cm.x, b[0].cm.y, b[0].cm.z, b[0].cl, b[0].cd, b[0].cy,
    ];
    for k in 0..9 {
        assert_eq!((w0[k] + bv[k]).to_bits(), w1[k].to_bits(), "{}", NAMES[k]);
        for n in 0..6 {
            let (a, x, y) = (
                vals(&without.derivs.u[n]),
                vals(&b[0].u[n]),
                vals(&with.derivs.u[n]),
            );
            assert_eq!((a[k] + x[k]).to_bits(), y[k].to_bits());
        }
    }
    // Bodies add no viscous drag, no alpha derivative and no control
    // sensitivity.
    assert_eq!(with.cdv, without.cdv);
    assert_eq!(with.loads.cl_a, without.loads.cl_a);
    assert_eq!(with.derivs.d, without.derivs.d);
    assert!(b[0].cd != 0.0);
}
