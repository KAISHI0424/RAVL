//! T326: BDFORC's body force sensitivities to the six unit components
//! (`CFBDY_U`, `CMBDY_U`, `CLBDY_U`, `CDBDY_U`, `CYBDY_U`), summed in body
//! order as BDFORC adds them to the totals: the `BTOTU` rows of
//! `reference/outputs/<case>/solver.txt`, on the samples with bodies (bd,
//! supra).
//!
//! - From VOLAR's own pipeline: bit for bit on Linux (the pipeline's `SRC`
//!   and `SRC_U` are AVL's there), elsewhere to 1e-10 of each row's
//!   largest value (the task's tolerance; sin and cos of alpha and the
//!   solve come from other libraries there).
//! - The samples are at Mach 0, where BDFORC's forces are quadratic in the
//!   flight state: the sensitivities equal central differences of
//!   [`body_force`] (with the strengths re-summed by GAMSUM), and the
//!   state-weighted sum of the sensitivities is twice the force.
//! - At Mach > 0, AVL's sensitivities keep `VEFF_U(K,K) = 1` although
//!   `VEFF` is divided by `beta`: u and the rotations are off by that
//!   factor, v and w are exact. VOLAR copies this.

use volar_aero::{
    BodyForce, BodyLine, Flow, LoadsDeriv, References, bodies_total_u, body_force, body_lines,
    body_strengths, image_planes, prandtl_glauert,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{ForceRow, SOLVER_CASES, SolverDump, reference_solver, runs_dir};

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

fn refs_of(file: &volar_io::avl::AvlFile) -> References {
    References {
        sref: file.header.sref_used(),
        cref: file.header.cref_used(),
        bref: file.header.bref_used(),
    }
}

const NAMES: [&str; 9] = [
    "CFTOT_U(1)",
    "CFTOT_U(2)",
    "CFTOT_U(3)",
    "CMTOT_U(1)",
    "CMTOT_U(2)",
    "CMTOT_U(3)",
    "CLTOT_U",
    "CDTOT_U",
    "CYTOT_U",
];

fn deriv_values(d: &LoadsDeriv) -> [f64; 9] {
    [
        d.cf.x, d.cf.y, d.cf.z, d.cm.x, d.cm.y, d.cm.z, d.cl, d.cd, d.cy,
    ]
}

fn force_values(b: &BodyForce) -> [f64; 9] {
    [
        b.cf.x, b.cf.y, b.cf.z, b.cm.x, b.cm.y, b.cm.z, b.cl, b.cd, b.cy,
    ]
}

fn row_values(r: &ForceRow) -> [f64; 9] {
    [
        r.cf[0], r.cf[1], r.cf[2], r.cm[0], r.cm[1], r.cm[2], r.cl, r.cd, r.cy,
    ]
}

/// One sample with bodies, set up as the solver dump's state.
struct Case {
    name: &'static str,
    dump: SolverDump,
    lines: Vec<BodyLine>,
    beta: f64,
    flow: Flow,
    alpha: f64,
    xyzref: [f64; 3],
    refs: References,
}

impl Case {
    /// VOLAR's forces at `flow`, with the strengths summed by GAMSUM.
    fn forces(&self, flow: &Flow) -> Vec<BodyForce> {
        let src = body_strengths(&self.lines, flow);
        self.lines
            .iter()
            .zip(&src)
            .map(|(line, s)| {
                let s: Vec<f64> = s.iter().map(|x| x.source).collect();
                body_force(
                    line,
                    &s,
                    self.beta,
                    flow,
                    self.alpha,
                    self.xyzref,
                    self.refs,
                )
            })
            .collect()
    }
}

fn cases() -> Vec<Case> {
    let out: Vec<_> = SOLVER_CASES
        .into_iter()
        .filter_map(|name| {
            let dump = reference_solver(name).unwrap();
            (dump.nbody > 0).then(|| {
                let (file, m) = load(name);
                let beta = prandtl_glauert(file.header.mach).unwrap();
                let xyzref = file.header.xyz_ref;
                let lines = body_lines(&m, beta, v3(xyzref), image_planes(&file.header).iysym);
                let st = dump.state.unwrap();
                Case {
                    name,
                    lines,
                    beta,
                    flow: Flow {
                        vinf: v3(st.vinf),
                        wrot: v3(st.wrot),
                    },
                    alpha: st.alpha,
                    xyzref,
                    refs: refs_of(&file),
                    dump,
                }
            })
        })
        .collect();
    assert_eq!(
        out.iter().map(|c| c.name).collect::<Vec<_>>(),
        ["bd", "supra"],
        "samples with bodies"
    );
    out
}

/// The flow with unit component `iu` (u, v, w, p, q, r) moved by `h`.
fn moved(flow: &Flow, iu: usize, h: f64) -> Flow {
    let mut f = *flow;
    match iu {
        0 => f.vinf.x += h,
        1 => f.vinf.y += h,
        2 => f.vinf.z += h,
        3 => f.wrot.x += h,
        4 => f.wrot.y += h,
        _ => f.wrot.z += h,
    }
    f
}

fn component(flow: &Flow, iu: usize) -> f64 {
    [
        flow.vinf.x,
        flow.vinf.y,
        flow.vinf.z,
        flow.wrot.x,
        flow.wrot.y,
        flow.wrot.z,
    ][iu]
}

#[test]
fn body_sensitivities_sum_to_avls_btotu_rows() {
    let mut rows = 0;
    for c in cases() {
        assert_eq!(c.dump.body_total_u.len(), 6, "{}: BTOTU rows", c.name);
        let total = bodies_total_u(&c.forces(&c.flow));
        for (iu, (got, want)) in total.iter().zip(&c.dump.body_total_u).enumerate() {
            let (got, want) = (deriv_values(got), row_values(want));
            let peak = want.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            assert!(peak > 0.0, "{}: unit {} all zero", c.name, iu + 1);
            for (k, name) in NAMES.iter().enumerate() {
                let ok = if volar_testdata::GLIBC_MATH {
                    got[k].to_bits() == want[k].to_bits()
                } else {
                    (got[k] - want[k]).abs() <= 1e-10 * peak
                };
                assert!(
                    ok,
                    "{}: unit {} {name}: {:e} vs {:e}",
                    c.name,
                    iu + 1,
                    got[k],
                    want[k]
                );
            }
            rows += 1;
        }
    }
    assert_eq!(rows, 12);
}

/// Each body's sensitivities, from the values at the flight state moved
/// by +-h in each unit component (exact for a quadratic but for rounding).
fn check_central_differences(c: &Case, units: &[usize], expect_equal: bool) -> usize {
    let base = c.forces(&c.flow);
    let mut checked = 0;
    for &iu in units {
        let h = 1e-3;
        let up = c.forces(&moved(&c.flow, iu, h));
        let dn = c.forces(&moved(&c.flow, iu, -h));
        for (b, f) in base.iter().enumerate() {
            let got = deriv_values(&f.u[iu]);
            let fd: Vec<f64> = force_values(&up[b])
                .iter()
                .zip(force_values(&dn[b]))
                .map(|(p, m)| (p - m) / (2.0 * h))
                .collect();
            let peak = fd.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            let worst = got
                .iter()
                .zip(&fd)
                .map(|(g, d)| (g - d).abs())
                .fold(0.0f64, f64::max);
            if expect_equal {
                assert!(
                    worst <= 1e-9 * peak,
                    "{}: body {} unit {}: off by {worst:e} of {peak:e}",
                    c.name,
                    b + 1,
                    iu + 1
                );
            } else {
                assert!(
                    worst > 1e-3 * peak,
                    "{}: body {} unit {}: AVL's quirk not kept ({worst:e} of {peak:e})",
                    c.name,
                    b + 1,
                    iu + 1
                );
            }
            checked += 1;
        }
    }
    checked
}

#[test]
fn at_mach_zero_the_sensitivities_are_the_derivatives() {
    let mut n = 0;
    for c in cases() {
        assert_eq!(c.beta, 1.0, "{}: sample at Mach 0", c.name);
        n += check_central_differences(&c, &[0, 1, 2, 3, 4, 5], true);
    }
    assert_eq!(n, 12);
}

#[test]
fn at_mach_zero_the_force_is_quadratic_in_the_state() {
    for c in cases() {
        for f in c.forces(&c.flow) {
            // Euler: sum over iu of state(iu) * d/d(iu) = 2 * value.
            let value = force_values(&f);
            let mut sum = [0.0f64; 9];
            for (iu, d) in f.u.iter().enumerate() {
                for (s, x) in sum.iter_mut().zip(deriv_values(d)) {
                    *s += component(&c.flow, iu) * x;
                }
            }
            let peak = value.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            assert!(peak > 0.0);
            for (k, name) in NAMES.iter().enumerate() {
                assert!(
                    (sum[k] - 2.0 * value[k]).abs() <= 1e-12 * peak,
                    "{}: {name}: {:e} vs {:e}",
                    c.name,
                    sum[k],
                    2.0 * value[k]
                );
            }
        }
    }
}

#[test]
fn at_mach_above_zero_avls_beta_quirk_is_kept() {
    // The sample bodies, tilted off the x axis (along x the projection
    // on the normal plane hides most of VEFF(1)) and set up at beta 0.6
    // (Mach 0.8).
    let mut n = 0;
    for mut c in cases() {
        c.beta = 0.6;
        for line in &mut c.lines {
            for p in &mut line.nodes {
                *p = Vec3::new(0.6 * p.x + 0.3, 0.5 * p.x + p.y + 0.4, 0.6 * p.x + p.z);
            }
        }
        // u and the rotations (whose rate moves VEFF(1)) carry AVL's
        // missing 1/beta; v and w do not.
        n += check_central_differences(&c, &[1, 2], true);
        n += check_central_differences(&c, &[0], false);
        // The x part of VEFF_U for p is 0 (r x e_x has none), so p too is
        // exact; q and r move VEFF(1) and carry the quirk.
        n += check_central_differences(&c, &[3], true);
        n += check_central_differences(&c, &[4, 5], false);
    }
    assert_eq!(n, 12);
}

#[test]
fn edge_cases_and_body_order_sum() {
    let c = cases().remove(0);
    let line = &c.lines[0];
    let nseg = line.nodes.len() - 1;
    let src: Vec<f64> = body_strengths(&c.lines, &c.flow)[0]
        .iter()
        .map(|s| s.source)
        .collect();
    let run = |line: &BodyLine, src: &[f64]| {
        body_force(line, src, c.beta, &c.flow, c.alpha, c.xyzref, c.refs)
    };
    let base = run(line, &src);
    // No unit strengths and no source: no sensitivity.
    let mut bare = line.clone();
    bare.strengths.clear();
    let none = run(&bare, &vec![0.0; nseg]);
    assert!(none.u.iter().all(|d| *d == LoadsDeriv::ZERO));
    // No unit strengths, but a source: only the UN_U * SRC part.
    let only_src = run(&bare, &src);
    assert!(only_src.u.iter().any(|d| *d != LoadsDeriv::ZERO));
    // Unit strengths but no source: only the UN * SRC_U part. The two
    // parts add up to the full sensitivity (to rounding).
    let only_unit = run(line, &vec![0.0; nseg]);
    for ((a, b), full) in only_src.u.iter().zip(&only_unit.u).zip(&base.u) {
        let (a, b, full) = (deriv_values(a), deriv_values(b), deriv_values(full));
        let peak = full.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for k in 0..9 {
            assert!((a[k] + b[k] - full[k]).abs() <= 1e-14 * peak);
        }
    }
    // A segment with fewer than six unit strengths counts as zero there.
    let mut short = line.clone();
    short.strengths[0].truncate(5);
    let s = run(&short, &vec![0.0; nseg]);
    let mut skip = line.clone();
    for u in &mut skip.strengths[0] {
        u.source = 0.0;
    }
    assert_eq!(s.u, run(&skip, &vec![0.0; nseg]).u);
    assert_ne!(s.u, only_unit.u);
    // The sensitivities don't touch the values.
    assert_eq!(force_values(&base), force_values(&run(&bare, &src)));
    // Summing in body order: none gives zero, one gives itself bit for
    // bit, the same body twice gives exactly double.
    assert!(bodies_total_u(&[]).iter().all(|d| *d == LoadsDeriv::ZERO));
    assert_eq!(bodies_total_u(std::slice::from_ref(&base)), base.u);
    let twice = bodies_total_u(&[base.clone(), base.clone()]);
    for (t, d) in twice.iter().zip(&base.u) {
        for (x, y) in deriv_values(t).iter().zip(deriv_values(d)) {
            assert_eq!(x.to_bits(), (2.0 * y).to_bits());
        }
    }
    // Two different bodies: the sum is the first plus the second.
    let other = run(&bare, &src);
    let both = bodies_total_u(&[base.clone(), other.clone()]);
    for ((t, a), b) in both.iter().zip(&base.u).zip(&other.u) {
        for ((x, y), z) in deriv_values(t)
            .iter()
            .zip(deriv_values(a))
            .zip(deriv_values(b))
        {
            assert_eq!(x.to_bits(), (0.0 + y + z).to_bits());
        }
    }
}
