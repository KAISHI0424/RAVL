//! T855: eigenvalue properties on the 39 sample systems (SYSMAT fed
//! `sys.txt`'s inputs): a similarity transform keeps the kept eigenvalues,
//! all 12 sum to the trace, and scaling A and the speed by k scales the
//! eigenvalues by k and keeps the same ones. 64 proptest cases each,
//! eigenvalues to 1e-9 of the spectral radius.
//!
//! T375: on random 12 by 12 matrices too: the eigenvalues come in exact
//! conjugate pairs, sum to the trace and multiply to the determinant, and a
//! similarity transform keeps them (to 1e-9 of the matrix norm); dropping
//! one value of a pair fails the checks.

use faer::linalg::solvers::DenseSolveCore;
use proptest::prelude::*;
use volar_dyn::eigen::{Eigenvalue, eigenvalues};
use volar_dyn::sysmat::{NSYS, SysInputs, ip, sysmat};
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

/// A system: A, V, Bref, Lunit.
type System = ([[f64; NSYS]; NSYS], f64, f64, f64);

fn systems() -> &'static [System] {
    static ALL: std::sync::OnceLock<Vec<System>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = Vec::new();
        for name in SYS_CASES {
            for s in sys_dump(name).unwrap() {
                let inp = inputs_of(&s.state);
                let a = sysmat(&inp).unwrap().a;
                out.push((a, inp.parval[ip::VEE], inp.bref, inp.unitl));
            }
        }
        assert_eq!(out.len(), 39);
        out
    })
}

fn radius(e: &[Eigenvalue]) -> f64 {
    e.iter().map(|x| x.re.hypot(x.im)).fold(0.0, f64::max)
}

/// Every value of `want` has an unused value of `got` within `tol`, and
/// the counts agree.
fn same_set(got: &[Eigenvalue], want: &[Eigenvalue], tol: f64) -> Result<(), String> {
    if got.len() != want.len() {
        return Err(format!("{} values, want {}", got.len(), want.len()));
    }
    let mut used = vec![false; got.len()];
    for w in want {
        let k = (0..got.len())
            .filter(|&k| !used[k])
            .min_by(|&a, &b| {
                let d = |k: usize| (got[k].re - w.re).hypot(got[k].im - w.im);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let d = (got[k].re - w.re).hypot(got[k].im - w.im);
        if d > tol {
            return Err(format!("{w:?}: nearest {:?} is {d:e} away", got[k]));
        }
        used[k] = true;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// T A T^-1 has the eigenvalues of A (T = I + 0.2 R, R in [-1, 1]).
    #[test]
    fn a_similarity_transform_keeps_them(
        which in 0usize..39,
        r in prop::collection::vec(-1.0f64..1.0, NSYS * NSYS),
    ) {
        let (a, vee, bref, unitl) = systems()[which];
        let t = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| {
            f64::from(u8::from(i == j)) + 0.2 * r[i * NSYS + j]
        });
        let ti = t.partial_piv_lu().inverse();
        let am = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]);
        let b = &t * &am * &ti;
        let b: [[f64; NSYS]; NSYS] = std::array::from_fn(|i| std::array::from_fn(|j| b[(i, j)]));
        let want = eigenvalues(&a, vee, bref, unitl).unwrap();
        let got = eigenvalues(&b, vee, bref, unitl).unwrap();
        let tol = 1e-9 * radius(&want);
        prop_assert!(same_set(&got, &want, tol).is_ok(), "{:?}", same_set(&got, &want, tol));
    }

    /// k A with speed k V: eigenvalues times k, the same ones kept.
    #[test]
    fn scaling_scales_them(which in 0usize..39, k in 0.01f64..100.0) {
        let (a, vee, bref, unitl) = systems()[which];
        let b: [[f64; NSYS]; NSYS] = std::array::from_fn(|i| std::array::from_fn(|j| k * a[i][j]));
        let want: Vec<Eigenvalue> = eigenvalues(&a, vee, bref, unitl)
            .unwrap()
            .iter()
            .map(|e| Eigenvalue { re: k * e.re, im: k * e.im })
            .collect();
        let got = eigenvalues(&b, k * vee, bref, unitl).unwrap();
        let tol = 1e-9 * radius(&want);
        prop_assert!(same_set(&got, &want, tol).is_ok(), "{:?}", same_set(&got, &want, tol));
    }
}

/// All 12 eigenvalues (no ETOL filter with zero speed) sum to the trace,
/// with no imaginary part left.
#[test]
fn all_of_them_sum_to_the_trace() {
    for (n, (a, _, bref, unitl)) in systems().iter().enumerate() {
        let all = eigenvalues(a, 0.0, *bref, *unitl).unwrap();
        assert_eq!(all.len(), NSYS, "system {n}");
        let trace: f64 = (0..NSYS).map(|i| a[i][i]).sum();
        let (re, im) = all.iter().fold((0.0, 0.0), |s, e| (s.0 + e.re, s.1 + e.im));
        let tol = 1e-9 * radius(&all);
        assert!(
            (re - trace).abs() <= tol,
            "system {n}: {re} vs trace {trace}"
        );
        assert!(im.abs() <= tol, "system {n}: imaginary sum {im}");
    }
}

/// All 12 eigenvalues of `a` (zero speed: no ETOL filter).
fn all(a: &[[f64; NSYS]; NSYS]) -> Vec<Eigenvalue> {
    eigenvalues(a, 0.0, 1.0, 1.0).unwrap()
}

/// The pair, trace and determinant checks of a full set of eigenvalues.
fn spectrum_checks(a: &[[f64; NSYS]; NSYS], e: &[Eigenvalue]) -> Result<(), String> {
    let norm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    if e.len() != NSYS {
        return Err(format!("{} eigenvalues", e.len()));
    }
    for v in e.iter().filter(|v| v.im != 0.0) {
        let pairs = e.iter().filter(|w| w.re == v.re && w.im == -v.im).count();
        if pairs != 1 {
            return Err(format!("{v:?} has {pairs} conjugates"));
        }
    }
    let trace: f64 = (0..NSYS).map(|i| a[i][i]).sum();
    let (re, im) = e.iter().fold((0.0, 0.0), |s, v| (s.0 + v.re, s.1 + v.im));
    if (re - trace).abs() > 1e-9 * norm || im.abs() > 1e-9 * norm {
        return Err(format!("sum {re} {im}, trace {trace}"));
    }
    // The product of the eigenvalues and the determinant (by faer's LU),
    // to 1e-9 of Hadamard's bound on the determinant (the product of the
    // row norms), which also covers matrices with zero eigenvalues.
    let (mut pr, mut pi) = (1.0f64, 0.0f64);
    for v in e {
        (pr, pi) = (pr * v.re - pi * v.im, pr * v.im + pi * v.re);
    }
    let hadamard: f64 = a
        .iter()
        .map(|row| row.iter().map(|x| x * x).sum::<f64>().sqrt())
        .product();
    let det = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]).determinant();
    if (pr - det).abs() > 1e-9 * hadamard || pi.abs() > 1e-9 * hadamard {
        return Err(format!(
            "product {pr} {pi}, determinant {det}, bound {hadamard}"
        ));
    }
    Ok(())
}

fn random_matrix(r: &[f64]) -> [[f64; NSYS]; NSYS] {
    std::array::from_fn(|i| std::array::from_fn(|j| r[i * NSYS + j]))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_matrices_pairs_trace_determinant(
        r in prop::collection::vec(-1.0f64..1.0, NSYS * NSYS),
    ) {
        let a = random_matrix(&r);
        let e = all(&a);
        prop_assert!(spectrum_checks(&a, &e).is_ok(), "{:?}", spectrum_checks(&a, &e));
    }

    #[test]
    fn random_matrices_similarity(
        r in prop::collection::vec(-1.0f64..1.0, NSYS * NSYS),
        q in prop::collection::vec(-1.0f64..1.0, NSYS * NSYS),
    ) {
        let a = random_matrix(&r);
        let t = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| {
            f64::from(u8::from(i == j)) + 0.2 * q[i * NSYS + j]
        });
        let ti = t.partial_piv_lu().inverse();
        let am = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]);
        let b = &t * &am * &ti;
        let b: [[f64; NSYS]; NSYS] = std::array::from_fn(|i| std::array::from_fn(|j| b[(i, j)]));
        let norm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
        let (ea, eb) = (all(&a), all(&b));
        prop_assert!(same_set(&eb, &ea, 1e-9 * norm).is_ok(), "{:?}", same_set(&eb, &ea, 1e-9 * norm));
    }
}

/// A set with one value of a complex pair dropped (and a stand-in added)
/// fails the checks.
#[test]
fn a_dropped_pair_member_fails() {
    let (a, ..) = systems()[0];
    let mut e = all(&a);
    let k = e.iter().position(|v| v.im > 0.0).unwrap();
    e[k] = Eigenvalue {
        re: e[k].re,
        im: 0.0,
    };
    assert!(spectrum_checks(&a, &e).is_err());
    assert!(spectrum_checks(&a, &all(&a)).is_ok());
}
