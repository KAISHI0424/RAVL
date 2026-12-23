//! T1189: eigenvalue condition numbers (`condition_numbers`). On the 39
//! reference run cases (SYSMAT's systems from `sys.txt`'s inputs) each
//! number equals the norm of `left_modes`' vector, is at least 1 (the
//! Cauchy-Schwarz bound for `w^H v = 1`, `|v| = 1`), and bounds how far
//! its eigenvalue moves: for 6 random perturbations of 1e-8 of A's largest
//! entry, every eigenvalue moves by at most its number times the
//! perturbation's 2-norm times 1.01 (the first-order bound with room for
//! the second-order term). T1198: the same for APPMAT's systems.

use volar_dyn::eigen::{condition_numbers, eigenmodes, eigenvalues, left_modes};
use volar_dyn::sysmat::{NSYS, SysInputs, appmat, ip, sysmat};
use volar_testdata::{SYS_CASES, SysState, sys_dump};

fn inputs_of(st: &SysState) -> SysInputs {
    let half = |v: &[f64; 6], m: usize| [v[3 * m], v[3 * m + 1], v[3 * m + 2]];
    SysInputs {
        parval: st.parval.clone().try_into().unwrap(),
        unitl: st.refs[0],
        sref: st.refs[1],
        cref: st.refs[2],
        bref: st.refs[3],
        amass: st.amass,
        ainer: st.ainer,
        vinf: st.vinf,
        wrot: st.wrot,
        cftot: half(&st.ftot, 0),
        cmtot: half(&st.ftot, 1),
        cftot_u: st.ftot_u.map(|r| half(&r, 0)),
        cmtot_u: st.ftot_u.map(|r| half(&r, 1)),
        cftot_d: st.ftot_d.iter().map(|r| half(r, 0)).collect(),
        cmtot_d: st.ftot_d.iter().map(|r| half(r, 1)).collect(),
    }
}

/// A small deterministic generator of numbers in [-1, 1).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }
}

fn norm2(e: &[[f64; NSYS]; NSYS]) -> f64 {
    let m = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| e[i][j]);
    m.singular_values().unwrap()[0]
}

#[test]
fn numbers_bound_the_eigenvalue_moves() {
    check(false, 1189);
}

/// T1198: the same check on APPMAT's systems (MODE's `C`), built after
/// SYSMAT's as MODE does (`RSYS` from it).
#[test]
fn numbers_bound_the_moves_of_approximate_systems() {
    check(true, 1198);
}

fn check(approximate: bool, seed: u64) {
    let mut rng = Lcg(seed);
    let (mut cases, mut checked) = (0, 0);
    let mut worst = 0.0f64;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
            let exact = sysmat(&inp).unwrap();
            let a = if approximate {
                appmat(&inp, exact.r).unwrap().a
            } else {
                exact.a
            };
            let modes = eigenmodes(&a, vee, bref, unitl).unwrap();
            let kappa = condition_numbers(&a, &modes).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            assert_eq!(kappa.len(), modes.len());
            for (k, l) in kappa.iter().zip(&left) {
                let n = l
                    .vector
                    .iter()
                    .map(|c| c.re * c.re + c.im * c.im)
                    .sum::<f64>()
                    .sqrt();
                assert!((k - n).abs() <= 1e-12 * n, "{name}");
                assert!(*k >= 1.0 - 1e-12, "{name}: {k}");
            }
            let big = a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
            for _ in 0..6 {
                let mut e = [[0.0; NSYS]; NSYS];
                let mut p = a;
                for i in 0..NSYS {
                    for j in 0..NSYS {
                        e[i][j] = 1e-8 * big * rng.next();
                        p[i][j] += e[i][j];
                    }
                }
                let size = norm2(&e);
                // No ETOL filter here: every eigenvalue of the perturbed A.
                let moved = eigenvalues(&p, 0.0, 1.0, 1.0).unwrap();
                for (m, k) in modes.iter().zip(&kappa) {
                    let d = moved
                        .iter()
                        .map(|q| (q.re - m.value.re).hypot(q.im - m.value.im))
                        .fold(f64::INFINITY, f64::min);
                    let bound = k * size;
                    assert!(d <= 1.01 * bound, "{name} run {}: {d:e} > {bound:e}", s.run);
                    worst = worst.max(d / bound);
                    checked += 1;
                }
            }
            cases += 1;
        }
    }
    eprintln!("worst move {worst:.3} of its bound");
    // 312 kept eigenvalues of SYSMAT's systems, and as many of APPMAT's.
    assert_eq!((cases, checked), (39, 6 * 312));
}
