//! T325: BDFORC's body forces (`CFBDY`, `CMBDY`, `CLBDY`, `CDBDY`,
//! `CYBDY`) and segment loading `DCPB` at the solver dumps' flight state
//! (`FBODY` and `DCPB` rows of `reference/outputs/<case>/solver.txt`), on
//! the samples with bodies (bd, supra).
//!
//! - From VOLAR's own pipeline: equal to AVL's to 1e-10 of each array's
//!   largest value.
//! - From AVL's own source strengths (`SRC` rows): bit for bit, except
//!   `CLBDY`, `CDBDY` off Linux (sin and cos of alpha from libm there:
//!   1e-15 of the force).
//! - Without a source strength there is no force; a zero-length segment
//!   has no loading; doubling the strengths doubles everything exactly.

use volar_aero::{
    BodyForce, Flow, References, body_force, body_forces, body_lines, body_strengths, image_planes,
    prandtl_glauert,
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

fn refs_of(file: &volar_io::avl::AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

fn values(b: &BodyForce) -> [f64; 9] {
    [
        b.cf.x, b.cf.y, b.cf.z, b.cm.x, b.cm.y, b.cm.z, b.cl, b.cd, b.cy,
    ]
}

const NAMES: [&str; 9] = [
    "CFBDY(1)", "CFBDY(2)", "CFBDY(3)", "CMBDY(1)", "CMBDY(2)", "CMBDY(3)", "CLBDY", "CDBDY",
    "CYBDY",
];

/// The samples with bodies, with VOLAR's body lines and AVL's dump.
fn cases() -> Vec<(&'static str, SolverDump, volar_io::avl::AvlFile, Mesh)> {
    let out: Vec<_> = SOLVER_CASES
        .into_iter()
        .filter_map(|case| {
            let d = reference_solver(case).unwrap();
            (d.nbody > 0).then(|| {
                let (file, m) = load(case);
                (case, d, file, m)
            })
        })
        .collect();
    assert_eq!(
        out.iter().map(|c| c.0).collect::<Vec<_>>(),
        ["bd", "supra"],
        "samples with bodies"
    );
    out
}

/// Each body's forces against FBODY and its segments against DCPB rows;
/// `tol` of each value, or an exact match when `None`: bit for bit, or
/// [`volar_testdata::OFF_GLIBC_PEAK_TOL`] of the peak force, moment or
/// `DCPB` of the case where the body nodes are not AVL's to the last
/// digit.
fn compare(case: &str, ours: &[BodyForce], d: &SolverDump, m: &Mesh, tol: Option<f64>) -> usize {
    assert_eq!(ours.len(), d.body_forces.len(), "{case}: bodies");
    let peak_of =
        |values: &mut dyn Iterator<Item = f64>| values.fold(0.0f64, |a, x| a.max(x.abs()));
    let peak_cf = peak_of(&mut d.body_forces.iter().flat_map(|r| r.cf));
    let peak_cm = peak_of(&mut d.body_forces.iter().flat_map(|r| r.cm));
    for (b, (o, r)) in ours.iter().zip(&d.body_forces).enumerate() {
        let want = [
            r.cf[0], r.cf[1], r.cf[2], r.cm[0], r.cm[1], r.cm[2], r.cl, r.cd, r.cy,
        ];
        let got = values(o);
        for (k, name) in NAMES.iter().enumerate() {
            // CL, CD and CY are the force turned by alpha.
            let peak = if (3..6).contains(&k) {
                peak_cm
            } else {
                peak_cf
            };
            let ok = match (tol, volar_testdata::exact_match_tol()) {
                (Some(t), _) => (got[k] - want[k]).abs() <= t * want[k].abs(),
                (None, None) => got[k].to_bits() == want[k].to_bits(),
                (None, Some(t)) => (got[k] - want[k]).abs() <= t * peak,
            };
            assert!(
                ok,
                "{case}: body {} {name}: {:e} vs {:e}",
                b + 1,
                got[k],
                want[k]
            );
        }
    }
    let rows: Vec<_> = ours
        .iter()
        .enumerate()
        .flat_map(|(b, o)| {
            let first = m.bodies[b].first_node;
            o.dcp
                .iter()
                .enumerate()
                .map(move |(l, v)| (b + 1, first + l + 1, *v))
        })
        .collect();
    assert_eq!(rows.len(), d.body_dcp.len(), "{case}: DCPB rows");
    let peak = d
        .body_dcp
        .iter()
        .flat_map(|r| r.2)
        .fold(0.0f64, |a, x| a.max(x.abs()));
    assert!(peak > 0.0);
    for ((b, l, v), (wb, wl, w)) in rows.iter().zip(&d.body_dcp) {
        assert_eq!((b, l), (wb, wl), "{case}");
        for (g, w) in [v.x, v.y, v.z].iter().zip(w) {
            let ok = match (tol, volar_testdata::exact_match_tol()) {
                (Some(t), _) | (None, Some(t)) => (g - w).abs() <= t * peak,
                (None, None) => g.to_bits() == w.to_bits(),
            };
            assert!(ok, "{case}: DCPB {b} {l}: {g:e} vs {w:e}");
        }
    }
    rows.len()
}

#[test]
fn body_forces_at_a_flight_state_are_avls() {
    let mut segments = 0;
    for (case, d, file, m) in cases() {
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let planes = image_planes(&file.header);
        let r = file.header.xyz_ref;
        let lines = body_lines(&m, beta, v3(r), planes.iysym);
        let flow = flow_of(&d);
        let sources: Vec<Vec<f64>> = body_strengths(&lines, &flow)
            .iter()
            .map(|b| b.iter().map(|s| s.source).collect())
            .collect();
        let alpha = d.state.unwrap().alpha;
        let f = body_forces(&lines, &sources, beta, &flow, alpha, r, refs_of(&file));
        segments += compare(case, &f, &d, &m, Some(1e-10));
    }
    assert_eq!(segments, 11 + 27);
}

/// AVL's own `SRC(l)` per body segment.
fn avl_sources(d: &SolverDump, m: &Mesh) -> Vec<Vec<f64>> {
    m.bodies
        .iter()
        .map(|b| (0..b.n_nodes).map(|l| d.src[b.first_node + l].0).collect())
        .collect()
}

#[test]
fn from_avls_own_source_strengths_it_is_bit_for_bit() {
    let mut segments = 0;
    for (case, d, file, m) in cases() {
        let beta = prandtl_glauert(file.header.mach).unwrap();
        assert_eq!(beta.to_bits(), d.betm.to_bits(), "{case}");
        let planes = image_planes(&file.header);
        let r = file.header.xyz_ref;
        let lines = body_lines(&m, beta, v3(r), planes.iysym);
        let alpha = d.state.unwrap().alpha;
        let src = avl_sources(&d, &m);
        let f = body_forces(&lines, &src, beta, &flow_of(&d), alpha, r, refs_of(&file));
        segments += compare(case, &f, &d, &m, None);
    }
    assert_eq!(segments, 11 + 27);
}

#[test]
fn edge_cases_and_linearity() {
    let (_, d, file, m) = cases().remove(0);
    let beta = prandtl_glauert(file.header.mach).unwrap();
    let r = file.header.xyz_ref;
    let lines = body_lines(&m, beta, v3(r), image_planes(&file.header).iysym);
    let flow = flow_of(&d);
    let alpha = d.state.unwrap().alpha;
    let refs = refs_of(&file);
    let src = avl_sources(&d, &m);
    let base = body_force(&lines[0], &src[0], beta, &flow, alpha, r, refs);
    // Zero strengths: zero force, moment and loading.
    let zero = body_force(
        &lines[0],
        &vec![0.0; src[0].len()],
        beta,
        &flow,
        alpha,
        r,
        refs,
    );
    assert!(values(&zero).iter().all(|&x| x == 0.0));
    assert!(zero.dcp.iter().all(|v| *v == Vec3::ZERO));
    // Doubled strengths: everything doubles exactly.
    let twice: Vec<f64> = src[0].iter().map(|s| 2.0 * s).collect();
    let dbl = body_force(&lines[0], &twice, beta, &flow, alpha, r, refs);
    for (a, b) in values(&base).iter().zip(values(&dbl)) {
        assert_eq!((2.0 * a).to_bits(), b.to_bits());
    }
    // A zero-length segment and zero radii: no loading there (DRLMI and
    // DINV are 0, as in AVL), and no NaN anywhere.
    let mut line = lines[0].clone();
    line.nodes[1] = line.nodes[0];
    line.radii[0] = 0.0;
    line.radii[1] = 0.0;
    let f = body_force(&line, &src[0], beta, &flow, alpha, r, refs);
    assert_eq!(f.dcp[0], Vec3::ZERO);
    assert!(values(&f).iter().all(|x| x.is_finite()));
    // Without rotation, moving the reference point leaves the force and
    // loading alone (bit for bit) and moves the moment.
    let still = Flow {
        vinf: flow.vinf,
        wrot: Vec3::ZERO,
    };
    let r1 = [r[0] + 1.5, r[1], r[2] - 0.5];
    let a = body_force(&lines[0], &src[0], beta, &still, alpha, r, refs);
    let g = body_force(&lines[0], &src[0], beta, &still, alpha, r1, refs);
    assert_eq!(
        (g.dcp, g.cf, g.cl, g.cd, g.cy),
        (a.dcp, a.cf, a.cl, a.cd, a.cy)
    );
    assert_ne!(g.cm, a.cm);
    // With rotation the effective velocity, and so the force, depends on
    // the reference point.
    let h = body_force(&lines[0], &src[0], beta, &flow, alpha, r1, refs);
    assert_ne!(h.cf, base.cf);
    // Compressibility (no sample with bodies has Mach > 0): without
    // rotation, BDFORC at beta equals BDFORC at beta 1 on the body
    // stretched by 1/beta in x with VINF.x scaled by 1/beta (to rounding),
    // for the forces and the loading.
    let pg = 0.6;
    let mut stretched = lines[0].clone();
    for p in &mut stretched.nodes {
        p.x /= pg;
    }
    let fast = Flow {
        vinf: Vec3::new(flow.vinf.x / pg, flow.vinf.y, flow.vinf.z),
        wrot: Vec3::ZERO,
    };
    let a = body_force(&lines[0], &src[0], pg, &still, alpha, r, refs);
    let b = body_force(&stretched, &src[0], 1.0, &fast, alpha, r, refs);
    let close = |x: f64, y: f64, size: f64| (x - y).abs() <= 1e-13 * size;
    let size = a.cf.x.abs() + a.cf.y.abs() + a.cf.z.abs();
    for (x, y) in [
        (a.cf.x, b.cf.x),
        (a.cf.y, b.cf.y),
        (a.cf.z, b.cf.z),
        (a.cl, b.cl),
        (a.cd, b.cd),
    ] {
        assert!(close(x, y, size), "{x:e} vs {y:e}");
    }
    let peak = a
        .dcp
        .iter()
        .map(|v| v.x.abs() + v.y.abs() + v.z.abs())
        .fold(0.0, f64::max);
    for (u, v) in a.dcp.iter().zip(&b.dcp) {
        assert!(close(u.x, v.x, peak) && close(u.y, v.y, peak) && close(u.z, v.z, peak));
    }
    // And it differs from the incompressible body's loading.
    let c = base_still(&lines[0], &src[0], &still, alpha, r, refs);
    let diff = a
        .dcp
        .iter()
        .zip(&c.dcp)
        .map(|(u, v)| (u.x - v.x).abs() + (u.y - v.y).abs() + (u.z - v.z).abs())
        .fold(0.0, f64::max);
    assert!(diff > 1e-3 * peak, "{diff:e} vs {peak:e}");
}

/// [`body_force`] at beta 1.
fn base_still(
    line: &volar_aero::BodyLine,
    src: &[f64],
    flow: &Flow,
    alpha: f64,
    r: [f64; 3],
    refs: References,
) -> BodyForce {
    body_force(line, src, 1.0, flow, alpha, r, refs)
}
