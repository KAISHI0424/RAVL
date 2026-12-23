//! T843: the eigenvectors of SYSMAT's system for every run case of the
//! 9 samples with `sys.txt` dumps: `A v = lambda v`, unit norm, never a
//! zero vector, conjugate pairs with conjugate vectors (as EIGSOL stores
//! them), real modes with real vectors, and the same kept eigenvalues as
//! `eigenvalues` (which T106 checks against AVL's eig.txt).

use volar_dyn::eigen::{Mode, eigenmodes, eigenvalues};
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

fn residual(a: &[[f64; NSYS]; NSYS], m: &Mode) -> f64 {
    (0..NSYS)
        .map(|i| {
            let (mut re, mut im) = (0.0, 0.0);
            for (j, v) in m.vector.iter().enumerate() {
                re += a[i][j] * v.re;
                im += a[i][j] * v.im;
            }
            let (l, v) = (m.value, m.vector[i]);
            re -= l.re * v.re - l.im * v.im;
            im -= l.re * v.im + l.im * v.re;
            re.hypot(im)
        })
        .fold(0.0, f64::max)
}

#[test]
fn eigenvectors_of_every_sample_run_case() {
    let (mut modes_seen, mut pairs, mut reals) = (0, 0, 0);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
            let modes = eigenmodes(&a, vee, bref, unitl).unwrap();
            let values = eigenvalues(&a, vee, bref, unitl).unwrap();
            assert_eq!(modes.len(), values.len(), "{name} run {}", s.run);
            let anorm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
            for (k, m) in modes.iter().enumerate() {
                let label = format!("{name} run {} mode {k} {:?}", s.run, m.value);
                // Same eigenvalue as `eigenvalues` returns (nearest match).
                let size = m.value.re.hypot(m.value.im);
                let d = values
                    .iter()
                    .map(|v| (v.re - m.value.re).hypot(v.im - m.value.im))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    d <= 1e-12 * size.max(anorm),
                    "{label}: nearest value {d:e} away"
                );
                // Unit 2-norm, so never a zero vector.
                let norm = m
                    .vector
                    .iter()
                    .map(|c| c.re * c.re + c.im * c.im)
                    .sum::<f64>()
                    .sqrt();
                assert!((norm - 1.0).abs() <= 1e-14, "{label}: norm {norm}");
                let r = residual(&a, m);
                assert!(
                    r <= 1e-10 * anorm * norm,
                    "{label}: residual {r:e}, |A| {anorm:e}"
                );
                if m.value.im == 0.0 {
                    assert!(
                        m.vector.iter().all(|c| c.im == 0.0),
                        "{label}: complex vector"
                    );
                    reals += 1;
                } else if m.value.im > 0.0 {
                    let partner = modes
                        .iter()
                        .find(|p| p.value.re == m.value.re && p.value.im == -m.value.im)
                        .unwrap_or_else(|| panic!("{label}: no conjugate"));
                    for (x, y) in m.vector.iter().zip(&partner.vector) {
                        assert!(
                            x.re == y.re && x.im == -y.im,
                            "{label}: vectors not conjugate"
                        );
                    }
                    pairs += 1;
                }
                modes_seen += 1;
            }
        }
    }
    // Pinned: the 312 kept modes of the 39 run cases (T106's count).
    assert_eq!(modes_seen, 312);
    assert_eq!(2 * pairs + reals, 312);
    // 101 oscillatory pairs and 110 real modes with glibc's libm (the
    // split of near-critical modes could move with another libm).
    if volar_testdata::GLIBC_MATH {
        assert_eq!((pairs, reals), (101, 110));
    }
}

/// A mutation guard: a vector of the wrong mode fails the residual check.
#[test]
fn residual_catches_a_wrong_vector() {
    let s = &sys_dump(SYS_CASES[0]).unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let mut modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let anorm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let other = modes
        .iter()
        .position(|m| (m.value.re - modes[0].value.re).hypot(m.value.im - modes[0].value.im) > 1e-3)
        .unwrap();
    modes[0].vector = modes[other].vector;
    assert!(residual(&a, &modes[0]) > 1e-6 * anorm);
}
