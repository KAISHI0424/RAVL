//! T886: first-order changes of each oscillatory mode's damping ratio and
//! natural frequency per stability derivative (`damping_change` of T865's
//! eigenvalue change) against five-point central differences of the
//! modes' damping ratio and frequency, for all 36 derivatives on plane's
//! run case; the closed forms on exact eigenvalue families; real modes
//! refused.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{
    Derivative, Eigenvalue, RealMode, damping_change, eigenmodes, eigenvalue_change, eigenvalues,
    left_modes,
};
use volar_dyn::sysmat::{NSYS, ip, sysmat};
use volar_testdata::sys_dump;

const STEP: f64 = 1e-4;

fn nearest(values: &[Eigenvalue], l: Eigenvalue) -> Eigenvalue {
    *values
        .iter()
        .min_by(|p, q| {
            let d = |e: &&Eigenvalue| (e.re - l.re).hypot(e.im - l.im);
            d(p).total_cmp(&d(q))
        })
        .unwrap()
}

/// Damping ratio and natural frequency of an eigenvalue.
fn zeta_omega(e: Eigenvalue) -> (f64, f64) {
    let w = e.re.hypot(e.im);
    (-e.re / w, w)
}

#[test]
fn plane_against_central_differences() {
    let s = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
    let modes = eigenmodes(&a, vee, bref, unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let anorm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let (mut checked, mut tight, mut refused, mut worst) = (0, 0, 0, 0.0f64);
    for d in Derivative::all() {
        let da = d.matrix_change(&inp).unwrap();
        let danorm = da.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
        let moved = |h: f64| -> [[f64; NSYS]; NSYS] {
            std::array::from_fn(|i| std::array::from_fn(|j| a[i][j] + h * da[i][j]))
        };
        let ev = |h: f64| eigenvalues(&moved(h), vee, bref, unitl).unwrap();
        for (i, (m, l)) in modes.iter().zip(&left).enumerate() {
            let change = eigenvalue_change(m, l, &da);
            let got = match damping_change(m.value, change) {
                Ok(g) => g,
                Err(e) => {
                    assert_eq!(e, RealMode(m.value));
                    refused += 1;
                    continue;
                }
            };
            let kappa = l
                .vector
                .iter()
                .map(|c| c.re * c.re + c.im * c.im)
                .sum::<f64>()
                .sqrt();
            let gap = modes
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, o)| (o.value.re - m.value.re).hypot(o.value.im - m.value.im))
                .fold(f64::INFINITY, f64::min)
                .min(m.value.re.hypot(m.value.im));
            if danorm == 0.0 {
                assert_eq!((got.damping_ratio, got.natural_frequency), (0.0, 0.0));
                checked += 1;
                continue;
            }
            let h = STEP * gap / (kappa * danorm);
            let at = |e: Vec<Eigenvalue>| zeta_omega(nearest(&e, m.value));
            let (p1, m1, p2, m2) = (at(ev(h)), at(ev(-h)), at(ev(2.0 * h)), at(ev(-2.0 * h)));
            let fd_zeta = (8.0 * (p1.0 - m1.0) - (p2.0 - m2.0)) / (12.0 * h);
            let fd_omega = (8.0 * (p1.1 - m1.1) - (p2.1 - m2.1)) / (12.0 * h);
            // Rounding of each stencil eigenvalue (about eps |A| kappa)
            // divided by h, as in T865; the damping ratio's share is that
            // over omega.
            let omega = m.value.re.hypot(m.value.im);
            let noise = 10.0 * f64::EPSILON * anorm * kappa * 1.5 / h;
            let scale_w = got.natural_frequency.abs().max(danorm);
            let scale_z = got.damping_ratio.abs().max(danorm / omega);
            let err_w = (fd_omega - got.natural_frequency).abs();
            let err_z = (fd_zeta - got.damping_ratio).abs();
            let what = format!("{} mode {:?}", d.name(), m.value);
            assert!(
                err_w <= 1e-6 * scale_w + noise,
                "{what}: omega {fd_omega} vs {}",
                got.natural_frequency
            );
            assert!(
                err_z <= 1e-6 * scale_z + noise / omega,
                "{what}: zeta {fd_zeta} vs {}",
                got.damping_ratio
            );
            if noise <= 1e-6 * scale_w && noise / omega <= 1e-6 * scale_z {
                tight += 1;
                worst = worst.max(err_w / scale_w).max(err_z / scale_z);
            }
            checked += 1;
        }
    }
    eprintln!("checked {checked}, tight {tight}, refused {refused}, worst tight {worst:e}");
    // Plane's 8 modes: 3 oscillatory pairs and 2 real modes.
    assert_eq!((checked, refused), (36 * 6, 36 * 2));
    // Most checks are tight (rounding allowance below 1e-6 of the change):
    // 144 of 216 on Linux; the rest are rounding-bound differences of
    // badly conditioned modes, as in T865.
    assert!(tight >= 130, "only {tight} tight");
}

#[test]
fn closed_forms_on_exact_changes() {
    // lambda = -zeta w + i w sqrt(1 - zeta^2): moving zeta alone at fixed
    // w, and w alone at fixed zeta.
    for (zeta, w) in [(0.1f64, 2.0f64), (0.7, 0.5), (-0.2, 3.0), (0.99, 1.0)] {
        let s = (1.0 - zeta * zeta).sqrt();
        let value = Eigenvalue {
            re: -zeta * w,
            im: w * s,
        };
        // d lambda / d zeta at fixed w.
        let dz = Eigenvalue {
            re: -w,
            im: -w * zeta / s,
        };
        let g = damping_change(value, dz).unwrap();
        assert!((g.damping_ratio - 1.0).abs() <= 1e-14, "{g:?}");
        assert!(g.natural_frequency.abs() <= 1e-14 * w, "{g:?}");
        // d lambda / d w at fixed zeta.
        let dw = Eigenvalue { re: -zeta, im: s };
        let g = damping_change(value, dw).unwrap();
        assert!(g.damping_ratio.abs() <= 1e-15, "{g:?}");
        assert!((g.natural_frequency - 1.0).abs() <= 1e-15, "{g:?}");
        // The conjugate gives the same changes.
        let c = |e: Eigenvalue| Eigenvalue {
            re: e.re,
            im: -e.im,
        };
        assert_eq!(damping_change(c(value), c(dz)), damping_change(value, dz));
    }
}

#[test]
fn real_modes_are_refused() {
    let v = Eigenvalue { re: -1.5, im: 0.0 };
    let e = damping_change(v, Eigenvalue { re: 1.0, im: 0.0 }).unwrap_err();
    assert_eq!(e, RealMode(v));
    assert_eq!(
        e.to_string(),
        "eigenvalue -1.5 is real: a real mode has no damping-ratio change"
    );
}
