//! T1223: `mass_sensitivities` (each mode's eigenvalue change per unit of
//! mass, Ixx, Iyy, Izz and, T1228, the products Ixy, Iyz, Izx, a product
//! stepped by at least the largest principal inertia's size) against Richardson central differences of the
//! eigenvalues themselves on every plane and b737 run case, to 1e-6 of
//! the mode's largest change plus the eigensolver's round-off over the
//! step (the spiral sits near the filtered zero eigenvalues and is badly
//! conditioned); refusals as SYSMAT's.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Eigenvalue, MassParameter, condition_numbers, eigenmodes, left_modes, mass_sensitivities,
};
use volar_dyn::sysmat::{Missing, NSYS, SysInputs, ip, sysmat};
use volar_testdata::sys_dump;

fn values(inp: &SysInputs) -> Vec<Eigenvalue> {
    let a = sysmat(inp).unwrap().a;
    eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl)
        .unwrap()
        .iter()
        .map(|m| m.value)
        .collect()
}

/// The eigenvalue of `vals` nearest to `at`.
fn nearest(vals: &[Eigenvalue], at: Eigenvalue) -> Eigenvalue {
    *vals
        .iter()
        .min_by(|a, b| {
            let d = |e: &Eigenvalue| (e.re - at.re).hypot(e.im - at.im);
            d(a).total_cmp(&d(b))
        })
        .unwrap()
}

#[test]
fn changes_equal_eigenvalue_differences() {
    let (mut checked, mut worst, mut with_products) = (0, 0.0f64, 0);
    // supra and supergee hold (round-off small) nonzero products.
    for name in ["plane", "b737", "supra", "supergee"] {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            if (3..6).any(|k| inp.parval[ip::IXX + k] != 0.0) {
                with_products += 1;
            }
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let table = mass_sensitivities(&inp, &modes, &left).unwrap();
            assert_eq!(
                table.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
                MassParameter::all()
            );
            // Central differences of each eigenvalue, Richardson.
            let fd: Vec<Vec<Eigenvalue>> = MassParameter::all()
                .iter()
                .map(|p| {
                    let k = p.index();
                    let h = 2e-2 * p.scale(&inp.parval);
                    let at = |x: f64| {
                        let mut q = inp.clone();
                        q.parval[k] += x;
                        values(&q)
                    };
                    let d = |h: f64| {
                        let (up, down) = (at(h), at(-h));
                        modes
                            .iter()
                            .map(|m| {
                                let (u, w) = (nearest(&up, m.value), nearest(&down, m.value));
                                ((u.re - w.re) / (2.0 * h), (u.im - w.im) / (2.0 * h))
                            })
                            .collect::<Vec<_>>()
                    };
                    // Two Richardson levels (error of order h^6): the
                    // steps stay large, as the spiral's eigenvalue sits
                    // near the filtered zero ones and rounds badly.
                    let (d1, d2, d4) = (d(h), d(0.5 * h), d(0.25 * h));
                    let r = |a: f64, b: f64| (4.0 * b - a) / 3.0;
                    d1.iter()
                        .zip(&d2)
                        .zip(&d4)
                        .map(|((a, b), c)| {
                            let (re1, re2) = (r(a.0, b.0), r(b.0, c.0));
                            let (im1, im2) = (r(a.1, b.1), r(b.1, c.1));
                            Eigenvalue {
                                re: (16.0 * re2 - re1) / 15.0,
                                im: (16.0 * im2 - im1) / 15.0,
                            }
                        })
                        .collect()
                })
                .collect();
            let kappa = condition_numbers(&a, &modes).unwrap();
            let norm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
            for k in 0..modes.len() {
                let big = table
                    .iter()
                    .map(|(_, r)| r[k].re.hypot(r[k].im))
                    .fold(0.0f64, f64::max);
                assert!(big > 0.0, "{name} mode {k}");
                for ((p, row), f) in table.iter().zip(&fd) {
                    // The eigensolver's error (backward error about NSYS
                    // eps |A|, times the condition number) over the
                    // smallest step: what the differences can carry.
                    let h = 2e-2 * p.scale(&inp.parval) / 4.0;
                    let noise = NSYS as f64 * f64::EPSILON * kappa[k] * norm / h;
                    let err = (row[k].re - f[k].re).hypot(row[k].im - f[k].im);
                    worst = worst.max(err / (1e-6 * big + noise));
                    assert!(
                        err <= 1e-6 * big + noise,
                        "{name} run {} mode {k} {p:?}: {:?} vs {:?} ({:e} of {big:e})",
                        s.run,
                        row[k],
                        f[k],
                        err / big
                    );
                }
                checked += 1;
            }
        }
    }
    assert!(checked >= 16, "{checked}");
    assert!(with_products > 0);
    eprintln!("worst gap {worst:.3} of its allowance");
}

#[test]
fn refusals_are_sysmats() {
    let s = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    for (k, want) in [
        (ip::MASS, vec![Missing::Mass]),
        (ip::IXX + 1, vec![Missing::Iyy]),
    ] {
        let mut bad = inp.clone();
        bad.parval[k] = 0.0;
        assert_eq!(mass_sensitivities(&bad, &modes, &left).unwrap_err(), want);
        assert_eq!(sysmat(&bad).unwrap_err(), want);
    }
    assert_eq!(MassParameter::Izz.index(), ip::IXX + 2);
    assert_eq!(MassParameter::Izx.index(), ip::IXX + 5);
}

/// T1228: a product's step size is the larger of its value and the
/// largest principal inertia; the others' their own value.
#[test]
fn product_steps() {
    let s = &sys_dump("plane").unwrap()[0];
    let mut inp = inputs_of(&s.state);
    for k in 3..6 {
        inp.parval[ip::IXX + k] = 0.0;
    }
    let largest = (0..3)
        .map(|k| inp.parval[ip::IXX + k].abs())
        .fold(0.0, f64::max);
    assert!(largest > 0.0);
    for p in [MassParameter::Ixy, MassParameter::Iyz, MassParameter::Izx] {
        assert_eq!(p.scale(&inp.parval), largest);
    }
    inp.parval[ip::IXX + 5] = -0.25 * largest;
    assert_eq!(MassParameter::Izx.scale(&inp.parval), largest);
    inp.parval[ip::IXX + 5] = -4.0 * largest;
    assert_eq!(MassParameter::Izx.scale(&inp.parval), 4.0 * largest);
    assert_eq!(
        MassParameter::Mass.scale(&inp.parval),
        inp.parval[ip::MASS].abs()
    );
}
