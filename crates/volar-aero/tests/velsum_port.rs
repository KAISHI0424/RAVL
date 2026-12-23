//! T082: the velocities at the control points and bound-vortex midpoints at
//! a flight state (AVL's `VELSUM`) equal AVL 3.52's
//! (`reference/outputs/<case>/solver.txt`: alpha 5 deg, beta -2 deg, WROT
//! (0.12, -0.05, 0.03), DELCON(n) = 0.5 n - 1, DELDES(n) = 0.25 n) on every
//! solver sample: `WC`, `WV` on every vortex, the bodies' `WCSRD`, `WVSRD`
//! on every vortex, and `WC_U`, `WV_U`, `WC_D`, `WV_D`, `WC_G`, `WV_G` on the
//! sampled rows, to 1e-10 of each array's largest component, built from
//! VOLAR's own circulation. From AVL's own circulation (the dump's GAMS,
//! GAMSD, GAMSG rows), `VELSUM` with VOLAR's velocity matrices is bit for
//! bit on Linux for the samples without bodies.

use volar_aero::{
    Flow, PointVelocities, Velocities, body_velocities, control_unit_solutions, core_size,
    design_unit_solutions, gamsum, image_planes, normalwash_aic, prandtl_glauert, source_core,
    unit_solutions, velocity_matrices, velsum,
};
use volar_geom::Vec3;
use volar_geom::input::load_avl_bytes;
use volar_geom::mesh::Mesh;
use volar_testdata::{
    EXTRA_SOLVER_CASES, SOLVER_CASES, SolverDump, VelRow, noise_unit_floor, reference_solver,
    solver_rows,
};

fn load(case: &str) -> (volar_io::avl::AvlFile, Mesh) {
    let dir = volar_testdata::solver_case_dir(case);
    let bytes = std::fs::read(dir.join(format!("{case}.avl"))).unwrap();
    let latin1 = volar_io::text::decode(&bytes).latin1;
    let file = load_avl_bytes(&bytes, &dir).unwrap_or_else(|e| panic!("{case}: {e}"));
    let mesh = Mesh::from_avl(&file, &dir, latin1).unwrap_or_else(|e| panic!("{case}: {e}"));
    (file, mesh)
}

/// VOLAR's (control, bound) velocities of one point.
type Pair = (Vec3, Vec3);
/// AVL's (control, bound) velocities of one point.
type AvlPair = ([f64; 3], [f64; 3]);

fn v3(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn parts(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// The bit-for-bit checks' tolerance off glibc, as a fraction of the
/// array's peak: 1e-12 (CLAUDE.md), except d81 and its twin d81t, whose
/// velocities from AVL's circulation differ by about 1e-12 of the peak on
/// macOS; Kaishi allowed 1e-11 of the peak for d81 and then d81t on
/// 2026-12-12 (Linux stays bit for bit). `gap`'s closely stacked wings
/// differ by about 3e-12 of the peak; Kaishi allowed it 1e-11 too (T820,
/// 2026-12-12).
fn off_glibc_peak_tol(what: &str) -> f64 {
    if what.starts_with("d81:") || what.starts_with("d81t:") || what.starts_with("gap:") {
        1e-11
    } else {
        1e-12
    }
}

/// The largest component of AVL's velocity pairs.
fn peak_of(want: &[AvlPair]) -> f64 {
    want.iter()
        .flat_map(|(c, v)| c.iter().chain(v))
        .fold(0.0f64, |a, x| a.max(x.abs()))
}

/// Compares (control, bound) velocity pairs: within `tol` of the largest
/// component of `want`, or bit for bit (Linux) when `tol` is `None`.
/// `largest` is the largest peak of the arrays `want` is one of (0 when it
/// stands alone): off glibc, an array of rounding noise (h's side-velocity
/// unit) is checked against Kaishi's absolute floor instead
/// ([`noise_unit_floor`], T820).
fn compare(what: &str, got: &[Pair], want: &[AvlPair], tol: Option<f64>, largest: f64) {
    assert_eq!(got.len(), want.len(), "{what}: count");
    let peak = peak_of(want);
    let floor = noise_unit_floor(peak, largest).filter(|_| !volar_testdata::GLIBC_MATH);
    for (i, ((gc, gv), (wc, wv))) in got.iter().zip(want).enumerate() {
        let g = parts(*gc).into_iter().chain(parts(*gv));
        for (k, (x, w)) in g.zip(wc.iter().chain(wv)).enumerate() {
            let ok = match (tol, floor) {
                (_, Some(f)) => (x - w).abs() <= f,
                (Some(t), None) => (x - w).abs() <= t * peak,
                (None, None) if volar_testdata::GLIBC_MATH => x.to_bits() == w.to_bits(),
                (None, None) => (x - w).abs() <= off_glibc_peak_tol(what) * peak,
            };
            assert!(ok, "{what}, entry {}, component {k}: {x:e} vs {w:e}", i + 1);
        }
    }
}

fn pairs(p: &PointVelocities) -> Vec<Pair> {
    p.control
        .iter()
        .copied()
        .zip(p.bound.iter().copied())
        .collect()
}

/// The sampled rows of `p`, with AVL's rows' numbers checked.
fn sampled(p: &PointVelocities, rows: &[VelRow]) -> (Vec<Pair>, Vec<AvlPair>) {
    let all = pairs(p);
    let got = rows.iter().map(|r| all[r.0 - 1]).collect();
    (got, rows.iter().map(|r| (r.1, r.2)).collect())
}

fn check(case: &str, d: &SolverDump, v: &Velocities, tol: Option<f64>) -> usize {
    let mut n = 0;
    compare(&format!("{case}: VEL"), &pairs(&v.total), &d.vel, tol, 0.0);
    n += d.vel.len();
    if d.nbody > 0 {
        compare(
            &format!("{case}: VSRD"),
            &pairs(&v.bodies),
            &d.vel_bodies,
            tol,
            0.0,
        );
        n += d.vel_bodies.len();
    } else {
        assert!(d.vel_bodies.is_empty());
        assert!(
            v.bodies
                .control
                .iter()
                .chain(&v.bodies.bound)
                .all(|w| *w == Vec3::ZERO)
        );
    }
    let rows = solver_rows(d.nvor);
    let groups = [
        ("VELU", v.unit.as_slice(), &d.vel_u),
        ("VELD", v.control.as_slice(), &d.vel_d),
        ("VELG", v.design.as_slice(), &d.vel_g),
    ];
    for (key, ours, avl) in groups {
        assert_eq!(ours.len(), avl.len(), "{case}: {key}");
        // The unit velocities are judged against the largest unit (T820).
        let largest = if key == "VELU" {
            avl.iter()
                .map(|rs| peak_of(&rs.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>()))
                .fold(0.0f64, f64::max)
        } else {
            0.0
        };
        for (k, (p, rs)) in ours.iter().zip(avl).enumerate() {
            assert_eq!(rs.iter().map(|r| r.0).collect::<Vec<_>>(), rows);
            let (g, w) = sampled(p, rs);
            compare(&format!("{case}: {key} {}", k + 1), &g, &w, tol, largest);
            n += rs.len();
        }
    }
    n
}

/// The VELSUM checks of one sample: (rows compared to a tolerance, rows
/// compared bit for bit).
fn check_velsum(case: &str) -> (usize, usize) {
    let (mut rows, mut exact_rows) = (0, 0);
    {
        let d = reference_solver(case).unwrap();
        let st = d.state.unwrap();
        let flow = Flow {
            vinf: v3(st.vinf),
            wrot: v3(st.wrot),
        };
        let (file, m) = load(case);
        let beta = prandtl_glauert(file.header.mach).unwrap();
        let planes = image_planes(&file.header);
        let core = core_size(&file.header);
        let aic = normalwash_aic(&m, beta, &planes, &core);
        let r = file.header.xyz_ref;
        let bv = body_velocities(&m, beta, &planes, source_core(&file.header), v3(r));
        let bodies = (d.nbody > 0).then_some(&bv);
        let wc = bodies.map(|b| b.at_control.as_slice());
        let g0 = unit_solutions(&m, &aic, r, wc).unwrap();
        let gd = control_unit_solutions(&m, &aic, r, wc).unwrap();
        let gg = design_unit_solutions(&m, &aic, r, wc).unwrap();
        let circ = gamsum(&g0, &gd, &gg, &d.delcon, &d.deldes, &flow);
        let mats = velocity_matrices(&m, beta, &planes, &core);
        assert_eq!(mats.n, d.nvor, "{case}");
        // The control-point matrix is the one the AIC is dotted from.
        for (i, v) in m.vortices.iter().enumerate() {
            let e = v.normal_control;
            for (j, w) in mats.at_control[i * mats.n..(i + 1) * mats.n]
                .iter()
                .enumerate()
            {
                if aic.lvnc[i] {
                    let a = w.x * e.x + w.y * e.y + w.z * e.z;
                    assert_eq!(a.to_bits(), aic.row(i)[j].to_bits(), "{case} AIC {i} {j}");
                }
            }
        }
        let v = velsum(&mats, &circ, bodies, &flow);
        rows += check(case, &d, &v, Some(1e-10));

        // VELSUM alone, from AVL's own circulation.
        let mut avl = circ.clone();
        avl.gam = d.gam_state.iter().map(|g| g.0).collect();
        avl.gam_u = std::array::from_fn(|u| d.gam_state.iter().map(|g| g.1[u]).collect());
        avl.gam_d = d.gam_d_state.clone();
        avl.gam_g = d.gam_g_state.clone();
        let a = velsum(&mats, &avl, bodies, &flow);
        if d.nbody == 0 {
            exact_rows += check(case, &d, &a, None);
        } else {
            // Body source/doublet velocities go through libm (sqrt, atan2)
            // in AVL's own order; off Linux supra's VSRD differs by up to
            // ~2.4e-12 of its peak (Kaishi approved 1e-11 off Linux,
            // 2026-12-06).
            let tol = if volar_testdata::GLIBC_MATH {
                1e-12
            } else {
                1e-11
            };
            rows += check(case, &d, &a, Some(tol));
        }
    }
    (rows, exact_rows)
}

/// The rows [`check_velsum`] compares for a sample with `nvor` vortices,
/// bodies or not, `nc` controls and `ng` design variables, in each pass.
fn per(nvor: usize, body: bool, nc: usize, ng: usize) -> usize {
    nvor + if body { nvor } else { 0 } + solver_rows(nvor).len() * (6 + nc + ng)
}

#[test]
fn velocities_at_a_flight_state_are_avls() {
    let (rows, exact_rows) = SOLVER_CASES
        .iter()
        .map(|c| check_velsum(c))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    // Per sample: VEL on every vortex, VSRD on every vortex with bodies,
    // and the sampled rows of 6 units, every control and every design
    // variable. The first pass checks every sample; the second checks the
    // samples without bodies bit for bit and bd, supra to 1e-12 (1e-11 off
    // Linux).
    let all = [
        per(294, false, 4, 0),
        per(56, false, 3, 0),
        per(484, true, 2, 0),
        per(1505, false, 5, 0),
        per(128, false, 0, 5),
        per(604, true, 4, 1),
    ];
    let with_bodies = all[2] + all[5];
    assert_eq!(rows, all.iter().sum::<usize>() + with_bodies);
    assert_eq!(exact_rows, all.iter().sum::<usize>() - with_bodies);
}

/// T815, T816, T817: the same checks on the samples AVL solves without
/// trim (up to 1618 vortices): every row compared in the first pass, and
/// again bit for bit (to 1e-12 with a body: sub, supra-big) from AVL's own
/// circulation.
#[test]
fn velocities_of_the_extra_samples_are_avls() {
    let mut got = Vec::new();
    let mut want = Vec::new();
    for case in EXTRA_SOLVER_CASES {
        let d = reference_solver(case).unwrap();
        got.push(check_velsum(case));
        let n = per(d.nvor, d.nbody > 0, d.ncontrol, d.ndesign);
        want.push(if d.nbody > 0 { (2 * n, 0) } else { (n, n) });
    }
    assert_eq!(got, want);
    // The counts come from the dumps; pin the sizes so a dump that loses
    // rows fails here too.
    let nvor: Vec<usize> = EXTRA_SOLVER_CASES
        .iter()
        .map(|c| reference_solver(c).unwrap().nvor)
        .collect();
    assert_eq!(
        nvor,
        [
            44, 44, 72, 96, 96, 50, 50, 50, 50, 50, 50, 100, 50, 50, 285, 128, 100, 288, 294, 198,
            192, 352, 352, 410, 410, 500, 604, 640, 660, 768, 774, 774, 960, 1038, 1398, 1550,
            1618, 768, 1080, 294, 294, 294
        ]
    );
}
