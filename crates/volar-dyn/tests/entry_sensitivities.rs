//! T1199: each eigenvalue's derivative with respect to each entry of A
//! (`entry_sensitivities`) against central differences of A's entries
//! (Richardson-extrapolated, a step moving the eigenvalue by 1e-4 of its
//! distance to the next one) on the 39 reference run cases (SYSMAT's
//! systems from sys.txt's inputs): within 1e-6 of the mode's largest
//! entry plus the eigensolver's round-off over the step. And their sum
//! against `eigenvalue_change` of a whole `dA`.

use volar_dyn::eigen::{
    Eigenvalue, eigenmodes, eigenvalue_change, eigenvalues, entry_sensitivities, left_modes,
};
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

/// The eigenvalue of `a` nearest to `near` (no ETOL filter).
fn nearest(a: &[[f64; NSYS]; NSYS], near: Eigenvalue) -> Eigenvalue {
    eigenvalues(a, 0.0, 1.0, 1.0)
        .unwrap()
        .into_iter()
        .min_by(|p, q| {
            let d = |e: &Eigenvalue| (e.re - near.re).hypot(e.im - near.im);
            d(p).total_cmp(&d(q))
        })
        .unwrap()
}

#[test]
fn entries_match_central_differences() {
    let (mut checked, mut worst) = (0usize, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let all = eigenvalues(&a, 0.0, 1.0, 1.0).unwrap();
            let norm = a.iter().flatten().map(|v| v * v).sum::<f64>().sqrt();
            for (m, l) in modes.iter().zip(&left) {
                let t = entry_sensitivities(m, l);
                let size = t
                    .iter()
                    .flatten()
                    .fold(0.0f64, |x, c| x.max(c.re.hypot(c.im)));
                // A step that moves the eigenvalue by 1e-4 of its distance
                // to the next one (the zero eigenvalues of x, y, z, psi
                // included), so the difference stays in the linear range.
                let gap = all
                    .iter()
                    .map(|e| (e.re - m.value.re).hypot(e.im - m.value.im))
                    .filter(|&d| d > 1e-9 * size)
                    .fold(f64::INFINITY, f64::min);
                let h = 1e-4 * gap / size;
                // The eigensolver's own error (backward error of about
                // NSYS eps |A|, times the condition number), divided by
                // the step: what a difference of two solves can carry.
                let kappa = l
                    .vector
                    .iter()
                    .map(|c| c.re * c.re + c.im * c.im)
                    .sum::<f64>()
                    .sqrt();
                let noise = NSYS as f64 * f64::EPSILON * kappa * norm / h;
                for i in 0..NSYS {
                    for j in 0..NSYS {
                        let central = |h: f64| {
                            let (mut p, mut q) = (a, a);
                            p[i][j] += h;
                            q[i][j] -= h;
                            let (lp, lq) = (nearest(&p, m.value), nearest(&q, m.value));
                            ((lp.re - lq.re) / (2.0 * h), (lp.im - lq.im) / (2.0 * h))
                        };
                        // Richardson: the h^2 error of the central
                        // difference cancels.
                        let (d1, d2) = (central(h), central(h / 2.0));
                        let fd = ((4.0 * d2.0 - d1.0) / 3.0, (4.0 * d2.1 - d1.1) / 3.0);
                        let gap = (fd.0 - t[i][j].re).hypot(fd.1 - t[i][j].im);
                        // 1e-6 of the mode's largest entry plus the solves'
                        // round-off.
                        assert!(
                            gap <= 1e-6 * size + noise,
                            "{name} run {} mode {:?} A[{i}][{j}]: {fd:?} vs {:?}",
                            s.run,
                            m.value,
                            t[i][j]
                        );
                        worst = worst.max(gap / (1e-6 * size + noise));
                        checked += 1;
                    }
                }
            }
        }
    }
    eprintln!("worst gap {worst:.3} of its allowance");
    assert_eq!(checked, 312 * NSYS * NSYS);
}

#[test]
fn entries_sum_to_eigenvalue_change() {
    let name = "b737";
    let s = &sys_dump(name).unwrap()[0];
    let inp = inputs_of(&s.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let da: [[f64; NSYS]; NSYS] =
        std::array::from_fn(|i| std::array::from_fn(|j| ((i * 7 + j * 3) % 11) as f64 - 5.0));
    for (m, l) in modes.iter().zip(&left) {
        let t = entry_sensitivities(m, l);
        let (mut re, mut im) = (0.0, 0.0);
        for i in 0..NSYS {
            for j in 0..NSYS {
                re += t[i][j].re * da[i][j];
                im += t[i][j].im * da[i][j];
            }
        }
        let c = eigenvalue_change(m, l, &da);
        let size = c.re.hypot(c.im).max(1.0);
        assert!((re - c.re).abs() <= 1e-12 * size && (im - c.im).abs() <= 1e-12 * size);
    }
}

/// T1220: `sensitivity_table` equals the entry derivatives summed against
/// each stability derivative's `dA`, on the 39 reference run cases, to
/// 1e-12 of each mode's largest table entry.
#[test]
fn entries_give_the_sensitivity_table() {
    use volar_dyn::eigen::{Derivative, sensitivity_table};
    let mut rows = 0;
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let table = sensitivity_table(&inp, &modes, &left).unwrap();
            let entries: Vec<_> = modes
                .iter()
                .zip(&left)
                .map(|(m, l)| entry_sensitivities(m, l))
                .collect();
            let big: Vec<f64> = (0..modes.len())
                .map(|k| {
                    table
                        .iter()
                        .map(|(_, v)| v[k].re.hypot(v[k].im))
                        .fold(0.0, f64::max)
                })
                .collect();
            assert_eq!(table.len(), Derivative::all().len());
            for (d, values) in &table {
                let da = d.matrix_change(&inp).unwrap();
                for (k, v) in values.iter().enumerate() {
                    let (mut re, mut im) = (0.0, 0.0);
                    for i in 0..NSYS {
                        for j in 0..NSYS {
                            re += entries[k][i][j].re * da[i][j];
                            im += entries[k][i][j].im * da[i][j];
                        }
                    }
                    let tol = 1e-12 * big[k].max(f64::MIN_POSITIVE);
                    assert!(
                        (re - v.re).abs() <= tol && (im - v.im).abs() <= tol,
                        "{name} {}: {re} {im} vs {v:?}",
                        d.name()
                    );
                }
                rows += 1;
            }
        }
    }
    assert_eq!(rows, 39 * 36);
}
