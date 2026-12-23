//! T328: TPFORC's strip circulations `GAMS` and the wake's crossflow
//! velocities `VY`, `VZ` at each strip's trace centre, with their unit
//! sensitivities, and `DWWAKE`: the `TPV` and `TPVU` rows of
//! `reference/outputs/<case>/solver.txt` (TPFORC's loops, copied into the
//! dump; `DWWAKE` from AERO's own TPFORC call) on all six samples.
//!
//! - From AVL's own circulation (`GAM`, `GAM_U` rows) and trace (`TPRT`
//!   rows): bit for bit on every system (only +, *, / and sqrt; no sample
//!   has a CORE line, so the strip chords from libm-built geometry never
//!   enter).
//! - From VOLAR's own pipeline: to 1e-10 of each array's largest value.
//! - The images: a plane of symmetry or the ground gives what a mirrored
//!   copy of the wake gives; for the image in both planes AVL adds the
//!   velocity but subtracts its sensitivities, and VOLAR keeps that.

use volar_aero::{
    Circulation, CoreSize, Flow, ImagePlanes, StripCirculation, TraceStrip, TraceVelocity,
    body_velocities, control_unit_solutions, core_size, design_unit_solutions, gamsum,
    image_planes, normalwash_aic, prandtl_glauert, source_core, strip_circulations,
    trace_velocities, trefftz_trace, unit_solutions,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{SOLVER_CASES, SolverDump, reference_solver, runs_dir};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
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

fn flow_of(d: &SolverDump) -> Flow {
    let st = d.state.unwrap();
    Flow {
        vinf: v3(st.vinf),
        wrot: v3(st.wrot),
    }
}

/// AVL's own circulation at the dump's flight state.
fn avl_circulation(d: &SolverDump) -> Circulation {
    Circulation {
        gam: d.gam_state.iter().map(|g| g.0).collect(),
        gam_u: std::array::from_fn(|u| d.gam_state.iter().map(|g| g.1[u]).collect()),
        gam_d: d.gam_d_state.clone(),
        gam_g: d.gam_g_state.clone(),
    }
}

/// AVL's own trace.
fn avl_trace(d: &SolverDump) -> Vec<TraceStrip> {
    d.trefftz_trace
        .iter()
        .map(|r| TraceStrip::from_points(v3(r.rt1), v3(r.rt2), v3(r.rtc)))
        .collect()
}

/// VOLAR's circulation from its own pipeline.
fn volar_circulation(
    case: &str,
    d: &SolverDump,
    file: &volar_io::avl::AvlFile,
    m: &Mesh,
) -> Circulation {
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let planes = image_planes(&file.header);
    let core = core_size(&file.header);
    let aic = normalwash_aic(m, beta, &planes, &core);
    let r = file.header.xyz_ref;
    let bv = body_velocities(m, beta, &planes, source_core(&file.header), v3(r));
    let wc = (d.nbody > 0).then_some(bv.at_control.as_slice());
    let g0 = unit_solutions(m, &aic, r, wc).unwrap_or_else(|e| panic!("{case}: {e:?}"));
    let gd = control_unit_solutions(m, &aic, r, wc).unwrap();
    let gg = design_unit_solutions(m, &aic, r, wc).unwrap();
    gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, &flow_of(d))
}

/// The 22 values of one strip: GAMS, VY, VZ, DWWAKE, then the U rows.
fn ours_of(g: &StripCirculation, v: &TraceVelocity) -> Vec<f64> {
    let mut out = vec![g.gams, v.vy, v.vz, v.dwwake];
    out.extend(g.gams_u);
    out.extend(v.vy_u);
    out.extend(v.vz_u);
    out
}

fn avl_of(r: &volar_testdata::TraceVelRow) -> Vec<f64> {
    let mut out = vec![r.gams, r.vy, r.vz, r.dwwake];
    out.extend(r.gams_u);
    out.extend(r.vy_u);
    out.extend(r.vz_u);
    out
}

fn name(k: usize) -> String {
    match k {
        0 => "GAMS".into(),
        1 => "VY".into(),
        2 => "VZ".into(),
        3 => "DWWAKE".into(),
        4..=9 => format!("GAMS_U({})", k - 3),
        10..=15 => format!("VY_U({})", k - 9),
        _ => format!("VZ_U({})", k - 15),
    }
}

/// Compare every strip, bit for bit (`None`) or to `tol` of the largest
/// value of the same quantity.
fn compare(
    case: &str,
    gs: &[StripCirculation],
    vs: &[TraceVelocity],
    d: &SolverDump,
    tol: Option<f64>,
) -> usize {
    assert_eq!(vs.len(), d.trefftz_vel.len(), "{case}: strips");
    let avl: Vec<Vec<f64>> = d.trefftz_vel.iter().map(avl_of).collect();
    let peak: Vec<f64> = (0..22)
        .map(|k| avl.iter().fold(0.0f64, |a, r| a.max(r[k].abs())))
        .collect();
    for (j, ((g, v), want)) in gs.iter().zip(vs).zip(&avl).enumerate() {
        for (k, (got, w)) in ours_of(g, v).iter().zip(want).enumerate() {
            let ok = match tol {
                None => got.to_bits() == w.to_bits(),
                Some(t) => (got - w).abs() <= t * peak[k],
            };
            assert!(ok, "{case}: strip {} {}: {got:e} vs {w:e}", j + 1, name(k));
        }
    }
    vs.len()
}

fn planes_of(file: &volar_io::avl::AvlFile) -> ImagePlanes {
    image_planes(&file.header)
}

#[test]
fn from_avls_circulation_and_trace_it_is_bit_for_bit() {
    let mut strips = 0;
    let mut y_images = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let planes = planes_of(&file);
        assert_eq!(planes.izsym, 0, "{case}: no sample has a ground image");
        y_images += usize::from(planes.iysym != 0);
        let gs = strip_circulations(&m, &avl_circulation(&d));
        let vs = trace_velocities(&m, &avl_trace(&d), &gs, planes, core_size(&file.header));
        strips += compare(case, &gs, &vs, &d, None);
    }
    assert_eq!(strips, 421);
    assert!(y_images >= 1, "a sample with a y image");
}

#[test]
fn from_volars_pipeline_it_is_avls() {
    let mut strips = 0;
    for case in SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        let (file, m) = load(case);
        let circ = volar_circulation(case, &d, &file, &m);
        let gs = strip_circulations(&m, &circ);
        let trace = trefftz_trace(&m, file.header.mach);
        let vs = trace_velocities(&m, &trace, &gs, planes_of(&file), core_size(&file.header));
        strips += compare(case, &gs, &vs, &d, Some(1e-10));
    }
    assert_eq!(strips, 421);
}

/// A one-component wing (testdes, 16 strips), its trace and AVL's
/// circulation there.
fn testdes() -> (Mesh, Vec<TraceStrip>, Vec<StripCirculation>, Flow) {
    let d = reference_solver("testdes").unwrap();
    let (_, m) = load("testdes");
    assert_eq!(m.surfaces.len(), 1);
    let gs = strip_circulations(&m, &avl_circulation(&d));
    (m, avl_trace(&d), gs, flow_of(&d))
}

const NONE: ImagePlanes = ImagePlanes {
    iysym: 0,
    ysym: 0.0,
    izsym: 0,
    zsym: 0.0,
};

const CORE: CoreSize = CoreSize {
    chord_fraction: 0.0,
    width_fraction: 2.0,
};

fn assert_close(a: &[TraceVelocity], b: &[TraceVelocity], what: &str) {
    let all = |v: &TraceVelocity| {
        let mut x = vec![v.vy, v.vz];
        x.extend(v.vy_u);
        x.extend(v.vz_u);
        x
    };
    let peak = a.iter().flat_map(all).fold(0.0f64, |m, x| m.max(x.abs()));
    assert!(peak > 0.0);
    for (j, (u, v)) in a.iter().zip(b).enumerate() {
        for (k, (x, y)) in all(u).iter().zip(all(v)).enumerate() {
            assert!(
                (x - y).abs() <= 1e-13 * peak,
                "{what}: strip {} value {k}: {x:e} vs {y:e}",
                j + 1
            );
        }
    }
}

#[test]
fn images_are_mirrored_copies_of_the_wake() {
    let (m, trace, gs, _) = testdes();
    let ns = m.strips.len();
    // Ground at z = -0.7: the image wake is the mirror in z with opposite
    // circulation (IZSYM = 1) or the same (IZSYM = -1).
    for (iz, sign) in [(1, -1.0), (-1, 1.0)] {
        let planes = ImagePlanes {
            izsym: iz,
            zsym: -0.7,
            ..NONE
        };
        let got = trace_velocities(&m, &trace, &gs, planes, CORE);
        let (m2, t2, g2) = stacked(
            &m,
            &trace,
            &gs,
            &[(|p| Vec3::new(p.x, p.y, -1.4 - p.z), sign, sign)],
        );
        let want = trace_velocities(&m2, &t2, &g2, NONE, CORE);
        assert_close(&got, &want[..ns], &format!("IZSYM {iz}"));
        // And the ground changes the velocities.
        let free = trace_velocities(&m, &trace, &gs, NONE, CORE);
        assert!((got[3].vz - free[3].vz).abs() > 1e-6 * free[3].vz.abs());
    }
    // Symmetry plane y = 0.3.
    for (iy, sign) in [(1, -1.0), (-1, 1.0)] {
        let planes = ImagePlanes {
            iysym: iy,
            ysym: 0.3,
            ..NONE
        };
        let got = trace_velocities(&m, &trace, &gs, planes, CORE);
        let (m2, t2, g2) = stacked(
            &m,
            &trace,
            &gs,
            &[(|p| Vec3::new(p.x, 0.6 - p.y, p.z), sign, sign)],
        );
        let want = trace_velocities(&m2, &t2, &g2, NONE, CORE);
        assert_close(&got, &want[..ns], &format!("IYSYM {iy}"));
    }
}

/// The wing's wake plus mapped copies: each `(map, sign, sign_u)` adds
/// a copy with circulation times `sign` and sensitivities times `sign_u`.
type Copy = (fn(Vec3) -> Vec3, f64, f64);

fn stacked(
    m: &Mesh,
    trace: &[TraceStrip],
    gs: &[StripCirculation],
    copies: &[Copy],
) -> (Mesh, Vec<TraceStrip>, Vec<StripCirculation>) {
    let mut m2 = m.clone();
    let mut t2 = trace.to_vec();
    let mut g2 = gs.to_vec();
    for &(map, sign, sign_u) in copies {
        m2.strips.extend(m.strips.iter().cloned());
        t2.extend(
            trace
                .iter()
                .map(|t| TraceStrip::from_points(map(t.rt1), map(t.rt2), map(t.rtc))),
        );
        g2.extend(gs.iter().map(|g| StripCirculation {
            gams: sign * g.gams,
            gams_u: g.gams_u.map(|x| sign_u * x),
            gams_d: g.gams_d.iter().map(|x| sign_u * x).collect(),
            gams_g: g.gams_g.iter().map(|x| sign_u * x).collect(),
        }));
    }
    (m2, t2, g2)
}

#[test]
fn both_images_keep_avls_sensitivity_sign() {
    let (m, trace, gs, _) = testdes();
    let ns = m.strips.len();
    let planes = ImagePlanes {
        iysym: 1,
        ysym: 0.0,
        izsym: 1,
        zsym: -0.5,
    };
    let got = trace_velocities(&m, &trace, &gs, planes, CORE);
    let y: fn(Vec3) -> Vec3 = |p| Vec3::new(p.x, -p.y, p.z);
    let z: fn(Vec3) -> Vec3 = |p| Vec3::new(p.x, p.y, -1.0 - p.z);
    let yz: fn(Vec3) -> Vec3 = |p| Vec3::new(p.x, -p.y, -1.0 - p.z);
    // y and z images: opposite circulation. Both: the same circulation for
    // the value (as physics and AVL have it), but AVL subtracts the
    // sensitivities there.
    let (m2, t2, g2) = stacked(
        &m,
        &trace,
        &gs,
        &[(y, -1.0, -1.0), (z, -1.0, -1.0), (yz, 1.0, -1.0)],
    );
    let want = trace_velocities(&m2, &t2, &g2, NONE, CORE);
    assert_close(&got, &want[..ns], "IYSYM and IZSYM");
    // The consistent sign would give other sensitivities.
    let (m3, t3, g3) = stacked(
        &m,
        &trace,
        &gs,
        &[(y, -1.0, -1.0), (z, -1.0, -1.0), (yz, 1.0, 1.0)],
    );
    let physical = trace_velocities(&m3, &t3, &g3, NONE, CORE);
    let diff = got
        .iter()
        .zip(&physical)
        .map(|(a, b)| (a.vy_u[0] - b.vy_u[0]).abs() + (a.vz_u[2] - b.vz_u[2]).abs())
        .fold(0.0, f64::max);
    assert!(diff > 1e-6, "{diff:e}");
}

#[test]
fn linear_in_the_flight_state_but_for_the_double_image() {
    let (m, trace, gs, flow) = testdes();
    let f = [
        flow.vinf.x,
        flow.vinf.y,
        flow.vinf.z,
        flow.wrot.x,
        flow.wrot.y,
        flow.wrot.z,
    ];
    let gap = |planes: ImagePlanes| -> f64 {
        let vs = trace_velocities(&m, &trace, &gs, planes, CORE);
        let peak = vs
            .iter()
            .fold(0.0f64, |a, v| a.max(v.vy.abs()).max(v.vz.abs()));
        vs.iter()
            .map(|v| {
                let y: f64 = (0..6).map(|u| f[u] * v.vy_u[u]).sum();
                let z: f64 = (0..6).map(|u| f[u] * v.vz_u[u]).sum();
                (y - v.vy).abs().max((z - v.vz).abs())
            })
            .fold(0.0, f64::max)
            / peak
    };
    // testdes has no controls: the state's GAMS is the U rows summed.
    for (j, g) in gs.iter().enumerate() {
        let s: f64 = (0..6).map(|u| f[u] * g.gams_u[u]).sum();
        assert!(
            (s - g.gams).abs() <= 1e-13 * g.gams.abs().max(1e-3),
            "strip {j}"
        );
    }
    let y = ImagePlanes { iysym: 1, ..NONE };
    let z = ImagePlanes {
        izsym: 1,
        zsym: -0.5,
        ..NONE
    };
    let yz = ImagePlanes {
        iysym: 1,
        izsym: 1,
        zsym: -0.5,
        ..NONE
    };
    for p in [NONE, y, z] {
        assert!(gap(p) <= 1e-12, "{p:?}: {:e}", gap(p));
    }
    assert!(gap(yz) > 1e-6, "double image: {:e}", gap(yz));
}

#[test]
fn cores_and_edge_cases() {
    let (m, trace, gs, _) = testdes();
    // One component: the core never applies.
    let big = CoreSize {
        chord_fraction: 5.0,
        width_fraction: 5.0,
    };
    assert_eq!(
        trace_velocities(&m, &trace, &gs, NONE, CORE),
        trace_velocities(&m, &trace, &gs, NONE, big)
    );
    // Another component: the core smooths that wake's own velocities.
    let mut m2 = m.clone();
    m2.surfaces[0].component += 1;
    let mut m3 = m.clone();
    m3.strips.extend(m.strips.iter().cloned());
    m3.surfaces.push(m2.surfaces[0].clone());
    let ns = m.strips.len();
    for s in &mut m3.strips[ns..] {
        s.surface = 1;
    }
    let shifted: Vec<TraceStrip> = trace
        .iter()
        .map(|t| {
            let d = Vec3::new(0.0, 0.0, 0.05);
            TraceStrip::from_points(t.rt1 + d, t.rt2 + d, t.rtc + d)
        })
        .collect();
    let mut t3 = trace.clone();
    t3.extend(shifted.iter().copied());
    let mut g3 = gs.clone();
    g3.extend(gs.iter().cloned());
    let plain = trace_velocities(
        &m3,
        &t3,
        &g3,
        NONE,
        CoreSize {
            chord_fraction: 0.0,
            width_fraction: 0.0,
        },
    );
    let cored = trace_velocities(&m3, &t3, &g3, NONE, CORE);
    assert_ne!(plain[0].vz, cored[0].vz);
    let chord = trace_velocities(
        &m3,
        &t3,
        &g3,
        NONE,
        CoreSize {
            chord_fraction: 1.0,
            width_fraction: 0.0,
        },
    );
    assert_ne!(chord[0].vz, plain[0].vz);
    // Zero circulation: no velocity; doubled circulation doubles it.
    let zero: Vec<StripCirculation> = gs
        .iter()
        .map(|_| StripCirculation {
            gams: 0.0,
            gams_u: [0.0; 6],
            gams_d: vec![],
            gams_g: vec![],
        })
        .collect();
    let z = trace_velocities(&m, &trace, &zero, NONE, CORE);
    assert!(
        z.iter()
            .all(|v| v.vy == 0.0 && v.vz == 0.0 && v.dwwake == 0.0)
    );
    let two: Vec<StripCirculation> = gs
        .iter()
        .map(|g| StripCirculation {
            gams: 2.0 * g.gams,
            gams_u: g.gams_u.map(|x| 2.0 * x),
            gams_d: vec![],
            gams_g: vec![],
        })
        .collect();
    let a = trace_velocities(&m, &trace, &gs, NONE, CORE);
    let b = trace_velocities(&m, &trace, &two, NONE, CORE);
    for (u, v) in a.iter().zip(&b) {
        assert_eq!((2.0 * u.vy).to_bits(), v.vy.to_bits());
        assert_eq!((2.0 * u.vz).to_bits(), v.vz.to_bits());
        assert_eq!(u.vy_u.map(|x| 2.0 * x), v.vy_u);
    }
    // DWWAKE is minus the velocity along the trace normal.
    for (t, v) in trace.iter().zip(&a) {
        assert_eq!(v.dwwake.to_bits(), (-(t.ny * v.vy + t.nz * v.vz)).to_bits());
    }
}
