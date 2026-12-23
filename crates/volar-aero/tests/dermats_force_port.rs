//! T336: DERMATS's stability-axis force derivatives: CL, CY and CD by
//! alpha, beta and the stability-axis rates p', q, r' (normalized), as
//! AVL's ST output prints them (`st-<n>.txt`, MRF format, 16 digits).
//!
//! - At all 23 ST states of the eight dumped samples and ellip (trimmed
//!   alpha, beta, rates and deflections as AVL printed them, with the run
//!   case's CG, Mach and CDo): the 15 force derivatives match to 1e-10 of
//!   the state's largest one.
//! - They are the derivatives: central differences of VOLAR's own totals
//!   in alpha (at fixed stability-axis rates), beta and each rate equal
//!   them to 1e-7, on samples with and without bodies, viscous polars and
//!   a y symmetry plane. AVL's one exception is kept and pinned: the
//!   side force's CDREF term (CDREF*V(2)*|V|) has no beta derivative.
//! - The stability-axis rates and `WROT_RX`, `WROT_RZ`, `WROT_A` are
//!   DERMATS's, in both axis conventions (DIR = -1 and +1).

use volar_aero::StabilityForce;
use volar_aero::{
    BodyForce, Flow, ForceDerivatives, Freestream, References, StabilityDeriv, Totals, VortexForce,
    aero_totals, body_force, body_lines, body_strengths, body_velocities, control_unit_solutions,
    core_size, design_unit_solutions, force_derivatives, gamsum, image_planes, normalwash_aic,
    prandtl_glauert, source_core, stability_force, stability_rates, strip_forces, strips_derivs,
    strips_viscous, surface_viscous_drag, surfaces_derivs, surfaces_loads, unit_solutions,
    velocity_matrices, velsum, vinfab, vortex_forces,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, VISCOUS_CASES, reference_case, runs_dir};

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

fn derivs_of(t: &Totals, s: &State, refs: References) -> ForceDerivatives {
    let rates = stability_rates(s.wrot(), s.alpha, DIR);
    force_derivatives(t, &s.freestream(), &rates, refs)
}

fn five(d: &StabilityDeriv) -> [f64; 5] {
    [d.alpha, d.beta, d.p, d.q, d.r]
}

#[test]
fn force_derivatives_of_avls_st_output() {
    let mut states = 0;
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
            let s = |k: &str| {
                t.scalar(k)
                    .unwrap_or_else(|| panic!("{case} st-{}: {k}", n + 1))
            };
            assert!(t.text.iter().any(|l| l.contains("Standard axis")));
            // EXEC's run-case Mach, CG and CDo.
            file.header.mach = s("Mach");
            file.header.xyz_ref = [s("Xref"), s("Yref"), s("Zref")];
            let cdref = run_cdo(case, n).unwrap_or(file.header.cdp_used());
            let dtr = std::f64::consts::PI / 180.0;
            let alpha = s("Alpha") * dtr;
            let (ca, sa) = (alpha.cos(), alpha.sin());
            // Body-axis rates as printed (pb/2V = DIR*WROT(1)*BREF/2), then
            // the stability-axis rates DERMATS forms from them.
            let w = Vec3::new(
                DIR * s("pb/2V") * 2.0 / refs.bref,
                s("qc/2V") * 2.0 / refs.cref,
                DIR * s("rb/2V") * 2.0 / refs.bref,
            );
            let state = State {
                alpha,
                beta: s("Beta") * dtr,
                rates: [
                    (w.x * ca + w.z * sa) * DIR,
                    w.y,
                    (w.z * ca - w.x * sa) * DIR,
                ],
                delcon: t.controls.iter().map(|c| c.1).collect(),
                deldes: t.designs.iter().map(|c| c.1).collect(),
            };
            let tot = chain(&file, &m)(&state, cdref);
            let d = derivs_of(&tot, &state, refs);
            let ours = [("CL", d.cl), ("CY", d.cy), ("CD", d.cd)];
            let names = ["a", "b", "p", "q", "r"];
            let size = ours.iter().fold(0.0f64, |a, (q, _)| {
                names
                    .iter()
                    .fold(a, |a, k| a.max(s(&format!("{q}{k}")).abs()))
            });
            assert!(size > 0.1, "{case}");
            for (q, x) in &ours {
                for (k, got) in names.iter().zip(five(x)) {
                    let want = s(&format!("{q}{k}"));
                    let err = (got - want).abs() / size;
                    worst = worst.max(err);
                    assert!(
                        err <= 1e-10,
                        "{case} st-{}: {q}{k} {got:e} vs {want:e}",
                        n + 1
                    );
                }
            }
            states += 1;
        }
    }
    assert_eq!(states, 23);
    eprintln!("worst ST force-derivative error: {worst:e} of the state's largest");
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

/// (CL, CY, CD) of the totals.
fn forces(t: &Totals) -> [f64; 3] {
    [t.loads.cl, t.loads.cy, t.loads.cd]
}

#[test]
fn they_are_the_derivatives() {
    let mut checked = 0;
    for case in ["vanilla", "bd", "testdes", "testcdcl_surface"] {
        let (file, m) = load(case);
        let refs = refs_of(&file);
        let run_b = chain_with_bodies(&file, &m);
        let run = |s: &State, c: f64| run_b(s, c).0;
        let base = State {
            alpha: 0.11,
            beta: -0.04,
            rates: [0.08, -0.03, 0.05],
            delcon: (0..m.n_controls).map(|i| 0.5 * i as f64 - 0.7).collect(),
            deldes: vec![0.2; m.n_designs],
        };
        let t0 = run(&base, 0.0);
        let d = derivs_of(&t0, &base, refs);
        let h = 1e-5;
        let scales = [1.0, 1.0, refs.bref / 2.0, refs.cref / 2.0, refs.bref / 2.0];
        for (k, &scale) in scales.iter().enumerate() {
            let at = |sign: f64| {
                let mut s = base.clone();
                match k {
                    0 => s.alpha += sign * h,
                    1 => s.beta += sign * h,
                    _ => s.rates[k - 2] += sign * h,
                }
                forces(&run(&s, 0.0))
            };
            let (p, q) = (at(1.0), at(-1.0));
            let mut ours = [five(&d.cl)[k], five(&d.cy)[k], five(&d.cd)[k]];
            if k == 0 {
                // AVL's WROT_A misses DIR (see quirk test below): the true
                // alpha derivative at fixed rates uses (-WROT(3), 0, WROT(1)).
                let w = base.wrot();
                let wa = stability_rates(w, base.alpha, DIR).wrot_a;
                let u = &t0.derivs.u;
                let fix = |f: fn(&volar_aero::LoadsDeriv) -> f64| {
                    f(&u[3]) * (-w.z - wa.x) + f(&u[5]) * (w.x - wa.z)
                };
                let fixes = [fix(|x| x.cl), fix(|x| x.cy), fix(|x| x.cd)];
                for (o, f) in ours.iter_mut().zip(fixes) {
                    *o += f;
                }
                // BDFORC adds no alpha derivative at fixed body force
                // (AVL has no CLBDY_A, CDBDY_A): the bodies' lift turns
                // into drag and back, -CDBDY and +CLBDY.
                let [bcl, bcd] = run_b(&base, 0.0).1;
                if !m.bodies.is_empty() {
                    assert!(bcd.abs() > 1e-5, "{case}");
                }
                ours[0] -= bcd;
                ours[2] += bcl;
            }
            for (i, name) in ["CL", "CY", "CD"].iter().enumerate() {
                // Per normalized rate: d/d(rb/2) = d/dr * 2/b.
                let fd = (p[i] - q[i]) / (2.0 * h) / scale;
                let size = ours.iter().fold(1e-2f64, |a, x| a.max(x.abs()));
                assert!(
                    (fd - ours[i]).abs() <= 1e-7 * size,
                    "{case}: {name} by variable {k}: {fd:e} vs {:e}",
                    ours[i]
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 4 * 5 * 3);
}

#[test]
fn side_force_cdref_term_has_no_beta_derivative() {
    // AERO adds CDREF*V(2)*|V| to CY but nothing to CYTOT_U: DERMATS's CYb
    // misses CDREF*d(V(2))/d(beta) = CDREF*VINF_B(2) (|V| = 1), while CD's
    // and CL's CDREF parts are exact.
    let (file, m) = load("vanilla");
    let refs = refs_of(&file);
    let run = chain(&file, &m);
    let base = State {
        alpha: 0.07,
        beta: 0.05,
        rates: [0.0; 3],
        delcon: vec![0.0; m.n_controls],
        deldes: vec![],
    };
    let cdref = 0.02;
    let h = 1e-5;
    let at = |b: f64| {
        let mut s = base.clone();
        s.beta += b;
        forces(&run(&s, cdref))
    };
    let (p, q) = (at(h), at(-h));
    let d = derivs_of(&run(&base, cdref), &base, refs);
    let fd_cy = (p[1] - q[1]) / (2.0 * h);
    let missing = cdref * base.freestream().v_beta.y;
    assert!(missing.abs() > 1e-3);
    assert!((fd_cy - (d.cy.beta + missing)).abs() <= 1e-8, "{fd_cy:e}");
    assert!((fd_cy - d.cy.beta).abs() > 0.5 * missing.abs());
    let fd_cd = (p[2] - q[2]) / (2.0 * h);
    assert!(
        (fd_cd - d.cd.beta).abs() <= 1e-8,
        "{fd_cd:e} vs {:e}",
        d.cd.beta
    );
}

#[test]
fn stability_rates_are_dermats() {
    for dir in [-1.0, 1.0] {
        for (alpha, w) in [
            (0.0, Vec3::new(0.1, 0.2, 0.3)),
            (0.3, Vec3::new(-0.05, 0.0, 0.4)),
            (-1.2, Vec3::new(0.0, -0.3, 0.0)),
        ] {
            let s = stability_rates(w, alpha, dir);
            let (ca, sa) = (f64::cos(alpha), f64::sin(alpha));
            assert_eq!(s.rx, (w.x * ca + w.z * sa) * dir);
            assert_eq!(s.ry, w.y);
            assert_eq!(s.rz, (w.z * ca - w.x * sa) * dir);
            // WROT_RX and WROT_RZ invert the rotation. WROT_A is
            // DIR*(-WROT(3), 0, WROT(1)): AVL's comment says (-WROT(3), 0,
            // WROT(1)), which only holds for DIR = +1; the code misses the
            // DIR that WROT_RX and WROT_RZ carry. VOLAR copies the code.
            let back = |rx: f64, rz: f64| {
                Vec3::new(
                    rx * s.wrot_rx.x + rz * s.wrot_rz.x,
                    0.0,
                    rx * s.wrot_rx.z + rz * s.wrot_rz.z,
                )
            };
            let b = back(s.rx, s.rz);
            assert!((b.x - w.x).abs() <= 1e-15 && (b.z - w.z).abs() <= 1e-15);
            assert!((s.wrot_a.x + dir * w.z).abs() <= 1e-15, "{dir} {alpha}");
            assert!((s.wrot_a.z - dir * w.x).abs() <= 1e-15, "{dir} {alpha}");
            assert_eq!((s.wrot_rx.y, s.wrot_rz.y, s.wrot_a.y), (0.0, 0.0, 0.0));
        }
    }
}

#[test]
fn alpha_derivative_with_rates_follows_avls_wrot_a() {
    // In AVL's standard axes (DIR = -1), DERMATS's WROT_A has the wrong
    // sign, so at nonzero roll or yaw rate CLa, CYa, CDa differ from the
    // derivative at fixed stability-axis rates by 2*(CX_U(4)*WROT(3) -
    // CX_U(6)*WROT(1)). VOLAR prints AVL's numbers; trimmed states (rates
    // about 0) are unaffected, which is why every ST output matches.
    let (file, m) = load("vanilla");
    let refs = refs_of(&file);
    let run = chain(&file, &m);
    let base = State {
        alpha: 0.1,
        beta: 0.0,
        rates: [0.1, 0.0, 0.06],
        delcon: vec![0.0; m.n_controls],
        deldes: vec![],
    };
    let t = run(&base, 0.0);
    let d = derivs_of(&t, &base, refs);
    let h = 1e-5;
    let at = |a: f64| {
        let mut s = base.clone();
        s.alpha += a;
        forces(&run(&s, 0.0))
    };
    let fd = (at(h)[0] - at(-h)[0]) / (2.0 * h);
    let w = base.wrot();
    let gap = 2.0 * (t.derivs.u[3].cl * w.z - t.derivs.u[5].cl * w.x);
    assert!(gap.abs() > 0.01, "{gap:e}");
    assert!(
        (d.cl.alpha - fd - gap).abs() <= 1e-7 * d.cl.alpha.abs(),
        "{:e} {fd:e} {gap:e}",
        d.cl.alpha
    );
}
