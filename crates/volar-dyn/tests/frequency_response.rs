//! T868: frequency responses `(i w I - A)^-1 B`: a first-order lag's closed
//! form, `-A^-1 B` at `w = 0` for nonsingular random matrices, and on every
//! sample system with a `sys.txt` dump the residual of the solve and the
//! modal sum over left and right eigenvectors (T866) for the eight
//! dynamic states (the position and heading states only add zero modes).

// Index loops kept: they read like the matrix formulas they check.
#![allow(clippy::needless_range_loop)]

use faer::Mat;
use faer::linalg::solvers::DenseSolveCore;
use proptest::prelude::*;
use volar_dyn::eigen::{Complex, eigenmodes, left_modes};
use volar_dyn::response::frequency_response;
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

fn cmul(a: Complex, b: Complex) -> Complex {
    Complex {
        re: a.re * b.re - a.im * b.im,
        im: a.re * b.im + a.im * b.re,
    }
}

fn cdiv(a: Complex, b: Complex) -> Complex {
    let d = b.re * b.re + b.im * b.im;
    Complex {
        re: (a.re * b.re + a.im * b.im) / d,
        im: (a.im * b.re - a.re * b.im) / d,
    }
}

#[test]
fn first_order_lag() {
    let mut a = [[0.0; NSYS]; NSYS];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = -1.0 - i as f64;
    }
    let b: Vec<Vec<f64>> = (0..NSYS).map(|i| vec![2.0, i as f64]).collect();
    for w in [0.0, 0.3, 4.0, 100.0] {
        let g = frequency_response(&a, &b, w);
        for i in 0..NSYS {
            for j in 0..2 {
                let want = cdiv(
                    Complex {
                        re: b[i][j],
                        im: 0.0,
                    },
                    Complex {
                        re: 1.0 + i as f64,
                        im: w,
                    },
                );
                let got = g[i][j];
                assert!(
                    (got.re - want.re).abs() <= 1e-15 && (got.im - want.im).abs() <= 1e-15,
                    "w {w} ({i},{j}): {got:?} vs {want:?}"
                );
            }
        }
    }
}

#[test]
fn residual_and_modal_sum_on_every_sample_system() {
    let (mut systems, mut modal, mut worst) = (0, 0, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let ss = sysmat(&inp).unwrap();
            let b: Vec<Vec<f64>> = if ss.b.first().map_or(0, Vec::len) == 0 {
                (0..NSYS).map(|i| vec![1.0 / (i as f64 + 1.0)]).collect()
            } else {
                ss.b.clone()
            };
            let nc = b[0].len();
            let modes = eigenmodes(&ss.a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&ss.a, &modes).unwrap();
            let kmax = left
                .iter()
                .map(|l| {
                    l.vector
                        .iter()
                        .map(|c| c.re * c.re + c.im * c.im)
                        .sum::<f64>()
                        .sqrt()
                })
                .fold(1.0, f64::max);
            for w in [0.1, 1.0, 10.0] {
                let g = frequency_response(&ss.a, &b, w);
                let gp = g
                    .iter()
                    .flatten()
                    .map(|c| c.re.hypot(c.im))
                    .fold(0.0, f64::max);
                let anorm = ss.a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
                // (i w I - A) G = B.
                for i in 0..NSYS {
                    for j in 0..nc {
                        let (mut re, mut im) = (-w * g[i][j].im, w * g[i][j].re);
                        for k in 0..NSYS {
                            re -= ss.a[i][k] * g[k][j].re;
                            im -= ss.a[i][k] * g[k][j].im;
                        }
                        let r = (re - b[i][j]).hypot(im);
                        assert!(
                            r <= 1e-12 * (anorm + w) * gp,
                            "{name} run {} w {w} ({i},{j}): residual {r:e}",
                            s.run
                        );
                    }
                }
                // The modal sum, when the eight dynamic modes are all kept.
                if modes.len() == 8 {
                    for i in 0..8 {
                        for j in 0..nc {
                            let mut sum = Complex { re: 0.0, im: 0.0 };
                            for (m, l) in modes.iter().zip(&left) {
                                // w_k^H b_j
                                let (mut pr, mut pi) = (0.0, 0.0);
                                for (k, c) in l.vector.iter().enumerate() {
                                    pr += c.re * b[k][j];
                                    pi -= c.im * b[k][j];
                                }
                                let num = cmul(m.vector[i], Complex { re: pr, im: pi });
                                let t = cdiv(
                                    num,
                                    Complex {
                                        re: -m.value.re,
                                        im: w - m.value.im,
                                    },
                                );
                                sum.re += t.re;
                                sum.im += t.im;
                            }
                            let d = (sum.re - g[i][j].re).hypot(sum.im - g[i][j].im) / gp;
                            // The eigenvectors carry round-off amplified by
                            // the modes' condition numbers kappa = |w| |v|.
                            assert!(
                                d <= 1e-12 * kmax,
                                "{name} run {} w {w} ({i},{j}): modal sum off by {d:e} (kappa {kmax:e})",
                                s.run
                            );
                            worst = worst.max(d / kmax);
                        }
                    }
                    modal += 1;
                }
            }
            systems += 1;
        }
    }
    assert_eq!(systems, 39);
    assert!(
        modal >= 3 * 33,
        "modal sums checked on {modal} (system, w) pairs"
    );
    eprintln!("modal pairs {modal}, worst {worst:e}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// At w = 0 the response is -A^-1 B for a nonsingular A (random, with a
    /// diagonal shift that keeps it away from singular).
    #[test]
    fn static_gain_of_nonsingular_matrices(
        r in prop::collection::vec(-1.0f64..1.0, NSYS * NSYS),
        bv in prop::collection::vec(-1.0f64..1.0, NSYS * 2),
    ) {
        let a: [[f64; NSYS]; NSYS] = std::array::from_fn(|i| std::array::from_fn(|j| r[i * NSYS + j] - if i == j { 5.0 } else { 0.0 }));
        let b: Vec<Vec<f64>> = (0..NSYS).map(|i| vec![bv[2 * i], bv[2 * i + 1]]).collect();
        let g = frequency_response(&a, &b, 0.0);
        let ai = Mat::<f64>::from_fn(NSYS, NSYS, |i, j| a[i][j]).partial_piv_lu().inverse();
        for i in 0..NSYS {
            for j in 0..2 {
                let want: f64 = -(0..NSYS).map(|k| ai[(i, k)] * b[k][j]).sum::<f64>();
                prop_assert!((g[i][j].re - want).abs() <= 1e-12 * want.abs().max(1.0), "({}, {}): {} vs {}", i, j, g[i][j].re, want);
                prop_assert!(g[i][j].im == 0.0 || g[i][j].im.abs() <= 1e-300);
            }
        }
    }
}
