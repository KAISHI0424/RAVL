//! T337: DERMATS's stability-axis moment derivatives (Cl', Cm, Cn' by
//! alpha, beta, p', q, r') and the control and design derivatives of the
//! forces and moments, as AVL's ST output prints them (`st-<n>.txt`).
//!
//! - At all 23 ST states of the eight dumped samples and ellip: the 15
//!   moment derivatives match to 1e-10 of the state's largest one, and
//!   the six rows of every control and design variable (CLd, CYd, CDd,
//!   Cld, Cmd, Cnd; 65 control and 10 design columns) to 1e-10 of each
//!   state's largest.
//! - They are the derivatives: central differences of VOLAR's own
//!   stability-axis moments in alpha (at fixed stability-axis rates),
//!   beta, each rate, each deflection and each design variable equal them
//!   (1e-7), with AVL's `WROT_A` sign slip accounted for.
//! - Flipping the axis sign `DIR` flips roll and yaw and keeps pitch.

use volar_aero::StabilityForce;
use volar_aero::{
    BodyForce, Flow, Freestream, MomentDerivatives, References, StabilityDeriv, Totals,
    VariableDerivative, VortexForce, aero_totals, body_force, body_lines, body_strengths,
    body_velocities, control_unit_solutions, core_size, design_unit_solutions, gamsum,
    image_planes, moment_derivatives, normalwash_aic, prandtl_glauert, source_core,
    stability_force, stability_rates, strip_forces, strips_derivs, strips_viscous,
    surface_viscous_drag, surfaces_derivs, surfaces_loads, unit_solutions, variable_derivatives,
    velocity_matrices, velsum, vinfab, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{MrfFile, SOLVER_CASES, VISCOUS_CASES, reference_case, runs_dir};

type AvlFile = volar_io::avl::AvlFile;

fn load(case: &str) -> (AvlFile, Mesh) {
    let dir = runs_dir();
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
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

/// A flight state: alpha, beta (radians), stability-axis rates RX, RY, RZ
/// (with DIR = -1, AVL's standard axes) and deflections.
#[derive(Clone)]
struct State {
    alpha: f64,
    beta: f64,
    rates: [f64; 3],
    delcon: Vec<f64>,
    deldes: Vec<f64>,
}

const DIR: f64 = -1.0;

impl State {
    fn freestream(&self) -> Freestream {
        vinfab(self.alpha, self.beta)
    }

    /// The body-axis rotation for the stability-axis rates (DERMATS's
    /// inverse: WROT(1) = RX*CA - RZ*SA, WROT(3) = RZ*CA + RX*SA, with DIR).
    fn wrot(&self) -> Vec3 {
        let (ca, sa) = (self.alpha.cos(), self.alpha.sin());
        let [rx, ry, rz] = self.rates;
        Vec3::new(DIR * (rx * ca - rz * sa), ry, DIR * (rz * ca + rx * sa))
    }

    fn flow(&self) -> Flow {
        Flow {
            vinf: self.freestream().v,
            wrot: self.wrot(),
        }
    }
}

/// VOLAR's solver chain for one file, set up once: AERO's totals at any
/// state, with `cdref`.
fn chain(file: &AvlFile, m: &Mesh) -> impl Fn(&State, f64) -> Totals {
    let run = chain_with_bodies(file, m);
    move |s: &State, cdref: f64| run(s, cdref).0
}

/// [`chain`], also returning the bodies' summed lift and drag as they
/// enter the totals (doubled with a y symmetry plane).
fn chain_with_bodies(file: &AvlFile, m: &Mesh) -> impl Fn(&State, f64) -> (Totals, [f64; 2]) {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let has_bodies = !m.bodies.is_empty();
    let wc = has_bodies.then_some(bv.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap();
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    let mats = velocity_matrices(m, beta, &planes, &core);
    let lines = body_lines(m, beta, v3(r), planes.iysym);
    let m = m.clone();
    let file = file.clone();
    move |s: &State, cdref: f64| {
        let flow = s.flow();
        let circ = gamsum(&g0, &gd, &gg, &s.delcon, &s.deldes, &flow);
        let vel = velsum(&mats, &circ, has_bodies.then_some(&bv), &flow);
        let f = vortex_forces(&m, &circ, &vel, &flow, r);
        let bodies: Vec<BodyForce> = lines
            .iter()
            .zip(body_strengths(&lines, &flow))
            .map(|(line, st)| {
                let src: Vec<f64> = st.iter().map(|x| x.source).collect();
                body_force(line, &src, beta, &flow, s.alpha, r, refs_of(&file))
            })
            .collect();
        let k = if planes.iysym == 1 { 2.0 } else { 1.0 };
        let cl: f64 = bodies.iter().map(|b| b.cl).sum();
        let cd: f64 = bodies.iter().map(|b| b.cd).sum();
        let t = totals_from(&file, &m, &f, &flow, s.alpha, &bodies, cdref);
        (t, [k * cl, k * cd])
    }
}

fn moments_of(t: &Totals, s: &State, refs: References) -> MomentDerivatives {
    let rates = stability_rates(s.wrot(), s.alpha, DIR);
    moment_derivatives(t, &s.freestream(), &rates, s.alpha, DIR, refs)
}

fn five(d: &StabilityDeriv) -> [f64; 5] {
    [d.alpha, d.beta, d.p, d.q, d.r]
}

fn six(d: &VariableDerivative) -> [f64; 6] {
    [d.cl, d.cy, d.cd, d.roll, d.pitch, d.yaw]
}

/// The `CDo` of run case `n` (0-based) of `<case>.run`; None without a
/// run file.
fn run_cdo(case: &str, n: usize) -> Option<f64> {
    let path = runs_dir().join(format!("{case}.run"));
    let text = std::fs::read_to_string(path).ok()?;
    let block = text.split(" Run case").nth(n + 1)?;
    let line = block.lines().find(|l| l.trim_start().starts_with("CDo"))?;
    let value = line.split('=').nth(1)?.split_whitespace().next()?;
    Some(value.parse().unwrap())
}

/// The state an ST (or FT) output was written at.
fn state_of(t: &MrfFile, refs: References, what: &str) -> State {
    let s = |k: &str| t.scalar(k).unwrap_or_else(|| panic!("{what}: {k}"));
    assert!(t.text.iter().any(|l| l.contains("Standard axis")));
    let dtr = std::f64::consts::PI / 180.0;
    let alpha = s("Alpha") * dtr;
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let w = Vec3::new(
        DIR * s("pb/2V") * 2.0 / refs.bref,
        s("qc/2V") * 2.0 / refs.cref,
        DIR * s("rb/2V") * 2.0 / refs.bref,
    );
    State {
        alpha,
        beta: s("Beta") * dtr,
        rates: [
            (w.x * ca + w.z * sa) * DIR,
            w.y,
            (w.z * ca - w.x * sa) * DIR,
        ],
        delcon: t.controls.iter().map(|c| c.1).collect(),
        deldes: t.designs.iter().map(|c| c.1).collect(),
    }
}

/// A row of per-variable values: a vector, or a scalar when there is one
/// variable.
fn row(t: &MrfFile, key: &str, n: usize, what: &str) -> Vec<f64> {
    let v = match t.vector(key) {
        Some(v) => v.to_vec(),
        None => vec![t.scalar(key).unwrap_or_else(|| panic!("{what}: {key}"))],
    };
    assert_eq!(v.len(), n, "{what}: {key}");
    v
}

#[test]
fn moment_and_variable_derivatives_of_avls_st_output() {
    let mut states = 0;
    let (mut controls, mut designs) = (0, 0);
    let mut worst = 0.0f64;
    let cases: Vec<&str> = SOLVER_CASES
        .into_iter()
        .chain(VISCOUS_CASES)
        .chain(["ellip"])
        .collect();
    for case in cases {
        let (mut file, m) = load(case);
        let refs = refs_of(&file);
        for (n, t) in reference_case(case).unwrap().stability.iter().enumerate() {
            let what = format!("{case} st-{}", n + 1);
            let s = |k: &str| t.scalar(k).unwrap_or_else(|| panic!("{what}: {k}"));
            file.header.mach = s("Mach");
            file.header.xyz_ref = [s("Xref"), s("Yref"), s("Zref")];
            let cdref = run_cdo(case, n).unwrap_or(file.header.cdp_used());
            let state = state_of(t, refs, &what);
            let tot = chain(&file, &m)(&state, cdref);
            let d = moments_of(&tot, &state, refs);
            let ours = [("Cl", d.cl), ("Cm", d.cm), ("Cn", d.cn)];
            let names = ["a", "b", "p", "q", "r"];
            let size = ours.iter().fold(0.0f64, |a, (q, _)| {
                names
                    .iter()
                    .fold(a, |a, k| a.max(s(&format!("{q}{k}")).abs()))
            });
            assert!(size > 0.05, "{what}");
            for (q, x) in &ours {
                for (k, got) in names.iter().zip(five(x)) {
                    let want = s(&format!("{q}{k}"));
                    let err = (got - want).abs() / size;
                    worst = worst.max(err);
                    assert!(err <= 1e-10, "{what}: {q}{k} {got:e} vs {want:e}");
                }
            }
            let (dc, dg) = variable_derivatives(&tot, state.alpha, DIR);
            assert_eq!((dc.len(), dg.len()), (m.n_controls, m.n_designs), "{what}");
            for (suffix, list) in [("d*", &dc), ("g*", &dg)] {
                if list.is_empty() {
                    continue;
                }
                let rows: Vec<Vec<f64>> = ["CL", "CY", "CD", "Cl", "Cm", "Cn"]
                    .iter()
                    .map(|q| row(t, &format!("{q}{suffix}"), list.len(), &what))
                    .collect();
                let size = rows.iter().flatten().fold(0.0f64, |a, x| a.max(x.abs()));
                assert!(size > 0.0, "{what}");
                for (k, x) in list.iter().enumerate() {
                    for (r, got) in rows.iter().zip(six(x)) {
                        let err = (got - r[k]).abs() / size;
                        worst = worst.max(err);
                        assert!(
                            err <= 1e-10,
                            "{what}: {suffix} variable {k}: {got:e} vs {:e}",
                            r[k]
                        );
                    }
                }
            }
            controls += dc.len();
            designs += dg.len();
            states += 1;
        }
    }
    assert_eq!(states, 23);
    // vanilla 5*4, plane 3, bd 7*2, b737 5, supra 5*4, ellip 3; testdes 5
    // designs, supra 5*1.
    assert_eq!((controls, designs), (65, 10));
    eprintln!("worst ST moment or variable derivative error: {worst:e}");
}

/// The stability-axis moments as the FT output prints them: Cl', Cm, Cn'.
fn moments(t: &Totals, alpha: f64, dir: f64) -> [f64; 3] {
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let cm = t.loads.cm;
    [
        dir * (cm.x * ca + cm.z * sa),
        cm.y,
        dir * (cm.z * ca - cm.x * sa),
    ]
}

#[test]
fn they_are_the_derivatives() {
    let mut checked = 0;
    for case in ["vanilla", "bd", "testdes", "testcdcl_surface"] {
        let (file, m) = load(case);
        let refs = refs_of(&file);
        let run = chain(&file, &m);
        let base = State {
            alpha: 0.11,
            beta: -0.04,
            rates: [0.08, -0.03, 0.05],
            delcon: (0..m.n_controls).map(|i| 0.5 * i as f64 - 0.7).collect(),
            deldes: vec![0.2; m.n_designs],
        };
        let t0 = run(&base, 0.0);
        let d = moments_of(&t0, &base, refs);
        let (dc, dg) = variable_derivatives(&t0, base.alpha, DIR);
        let h = 1e-5;
        let scales = [1.0, 1.0, refs.bref / 2.0, refs.cref / 2.0, refs.bref / 2.0];
        let nvar = 5 + m.n_controls + m.n_designs;
        for k in 0..nvar {
            let at = |sign: f64| {
                let mut s = base.clone();
                match k {
                    0 => s.alpha += sign * h,
                    1 => s.beta += sign * h,
                    2..=4 => s.rates[k - 2] += sign * h,
                    _ if k < 5 + m.n_controls => s.delcon[k - 5] += sign * h,
                    _ => s.deldes[k - 5 - m.n_controls] += sign * h,
                }
                moments(&run(&s, 0.0), s.alpha, DIR)
            };
            let (p, q) = (at(1.0), at(-1.0));
            let mut ours = if k < 5 {
                [five(&d.cl)[k], five(&d.cm)[k], five(&d.cn)[k]]
            } else if k < 5 + m.n_controls {
                let x = &dc[k - 5];
                [x.roll, x.pitch, x.yaw]
            } else {
                let x = &dg[k - 5 - m.n_controls];
                [x.roll, x.pitch, x.yaw]
            };
            if k == 0 {
                // AVL's WROT_A misses DIR: the true alpha derivative at
                // fixed rates uses (-WROT(3), 0, WROT(1)) (T336).
                let w = base.wrot();
                let wa = stability_rates(w, base.alpha, DIR).wrot_a;
                let (ca, sa) = (base.alpha.cos(), base.alpha.sin());
                let u = &t0.derivs.u;
                let gap = |f: &dyn Fn(Vec3) -> f64| {
                    f(u[3].cm) * (-w.z - wa.x) + f(u[5].cm) * (w.x - wa.z)
                };
                ours[0] += gap(&|c: Vec3| DIR * (c.x * ca + c.z * sa));
                ours[1] += gap(&|c: Vec3| c.y);
                ours[2] += gap(&|c: Vec3| DIR * (c.z * ca - c.x * sa));
            }
            let scale = if k < 5 { scales[k] } else { 1.0 };
            let size = ours.iter().fold(1e-2f64, |a, x| a.max(x.abs()));
            for (i, name) in ["Cl'", "Cm", "Cn'"].iter().enumerate() {
                let fd = (p[i] - q[i]) / (2.0 * h) / scale;
                assert!(
                    (fd - ours[i]).abs() <= 1e-7 * size,
                    "{case}: {name} by variable {k}: {fd:e} vs {:e}",
                    ours[i]
                );
                checked += 1;
            }
        }
    }
    // 5 state variables per sample, 4 + 2 controls, 5 designs.
    assert_eq!(checked, (4 * 5 + 6 + 5) * 3);
}

#[test]
fn axis_sign_flips_roll_and_yaw_only() {
    let (file, m) = load("vanilla");
    let refs = refs_of(&file);
    let s = State {
        alpha: 0.09,
        beta: 0.03,
        rates: [0.0; 3],
        delcon: vec![0.4; m.n_controls],
        deldes: vec![],
    };
    let t = chain(&file, &m)(&s, 0.0);
    let fs = s.freestream();
    // Zero rates: the same body-axis rotation in both conventions.
    let both = [-1.0, 1.0].map(|dir| {
        let rates = stability_rates(s.wrot(), s.alpha, dir);
        (
            moment_derivatives(&t, &fs, &rates, s.alpha, dir, refs),
            variable_derivatives(&t, s.alpha, dir).0,
        )
    });
    let (a, b) = (&both[0], &both[1]);
    // alpha and beta derivatives flip with DIR; the rate derivatives of
    // roll and yaw carry DIR twice (the rate's own sign), so they stay.
    assert_eq!((a.0.cl.alpha, a.0.cl.beta), (-b.0.cl.alpha, -b.0.cl.beta));
    assert_eq!((a.0.cn.alpha, a.0.cn.beta), (-b.0.cn.alpha, -b.0.cn.beta));
    assert_eq!((a.0.cl.p, a.0.cl.r), (b.0.cl.p, b.0.cl.r));
    assert_eq!((a.0.cn.p, a.0.cn.r), (b.0.cn.p, b.0.cn.r));
    assert_eq!(a.0.cl.q, -b.0.cl.q);
    assert_eq!(
        (a.0.cm.alpha, a.0.cm.beta, a.0.cm.q),
        (b.0.cm.alpha, b.0.cm.beta, b.0.cm.q)
    );
    assert_eq!((a.0.cm.p, a.0.cm.r), (-b.0.cm.p, -b.0.cm.r));
    for (x, y) in a.1.iter().zip(&b.1) {
        assert_eq!((x.roll, x.yaw), (-y.roll, -y.yaw));
        assert_eq!((x.cl, x.cy, x.cd, x.pitch), (y.cl, y.cy, y.cd, y.pitch));
        assert!(x.roll != 0.0 || x.pitch != 0.0);
    }
    assert!(a.0.cl.beta != 0.0 && a.0.cn.r != 0.0 && a.0.cm.p != 0.0);
}
