//! T865: the first-order eigenvalue change `w^H dA v` (left and right
//! eigenvectors from T866) against central differences of the eigenvalues
//! when one stability derivative of SYSMAT's inputs moves, on every run
//! case of the 9 samples with `sys.txt` dumps, and against exact
//! eigenvalue derivatives of matrix families `S D(t) S^-1`.

use faer::linalg::solvers::DenseSolveCore;
use volar_dyn::eigen::{Eigenvalue, eigenmodes, eigenvalue_change, eigenvalues, left_modes};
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

/// The moment derivatives moved: (state index of `cmtot_u`, moment axis,
/// name). Pitch stiffness and damping, yaw stiffness and damping, roll
/// damping, dihedral effect.
const DERIVS: [(usize, usize, &str); 6] = [
    (2, 1, "Cm_w"),
    (4, 1, "Cm_q"),
    (1, 2, "Cn_v"),
    (5, 2, "Cn_r"),
    (3, 0, "Cl_p"),
    (1, 0, "Cl_v"),
];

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

#[test]
fn eigenvalue_change_equals_central_differences() {
    let (mut checked, mut tight, mut worst) = (0, 0, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
            let modes = eigenmodes(&a, vee, bref, unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            let anorm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
            for (iu, k, what) in DERIVS {
                let c = inp.cmtot_u[iu][k];
                // dA per unit change of the derivative (SYSMAT is affine in
                // it, so a unit step gives it exactly), then a step that
                // moves A by 1e-6 of its norm.
                let moved = |d: f64| {
                    let mut p = inp.clone();
                    p.cmtot_u[iu][k] = c + d;
                    sysmat(&p).unwrap().a
                };
                let (a1, a0) = (moved(0.5), moved(-0.5));
                let da: [[f64; NSYS]; NSYS] =
                    std::array::from_fn(|i| std::array::from_fn(|j| a1[i][j] - a0[i][j]));
                let danorm = da.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
                let ev = |d: f64| eigenvalues(&moved(d), vee, bref, unitl).unwrap();
                for (i, (m, l)) in modes.iter().zip(&left).enumerate() {
                    let d = eigenvalue_change(m, l, &da);
                    // The bound |d lambda| <= kappa |dA| (kappa = |w| |v|,
                    // |v| = 1), and the distance to the nearest other mode.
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
                    // A step that moves the eigenvalue by at most STEP of
                    // that distance.
                    let h = STEP * gap / (kappa * danorm);
                    let at = |e: Vec<Eigenvalue>| nearest(&e, m.value);
                    let (a, b, c2, d2) = (at(ev(h)), at(ev(-h)), at(ev(2.0 * h)), at(ev(-2.0 * h)));
                    // Five-point central difference (error of order h^4).
                    let nr = (8.0 * (a.re - b.re) - (c2.re - d2.re)) / (12.0 * h);
                    let ni = (8.0 * (a.im - b.im) - (c2.im - d2.im)) / (12.0 * h);
                    // Each eigenvalue of the stencil carries a rounding error
                    // of about eps |A| kappa, which the stencil divides by h
                    // (weights 18/12); allow ten times that on top of 1e-6
                    // of the change's own size (or of |dA| when the
                    // derivative does not move the mode).
                    let noise = 10.0 * f64::EPSILON * anorm * kappa * 1.5 / h;
                    let scale = d.re.hypot(d.im).max(danorm);
                    let err = (nr - d.re).hypot(ni - d.im);
                    assert!(
                        err <= 1e-6 * scale + noise,
                        "{name} run {} {what} mode {:?}: {err:e} > {:e} + {noise:e} ({nr}, {ni}) vs {d:?}",
                        s.run,
                        m.value,
                        1e-6 * scale
                    );
                    if noise <= 1e-6 * scale {
                        tight += 1;
                        worst = worst.max(err / scale);
                    }
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 312 * DERIVS.len());
    // Most checks are tight (the rounding allowance below 1e-6 of the
    // change): 1,482 of 1,872 on Linux. The rest are badly conditioned
    // modes (spirals with kappa up to 6e4) whose finite differences are
    // rounding-bound.
    assert!(tight >= 1400, "only {tight} of {checked} checks are tight");
    eprintln!("worst tight {worst:e}, tight {tight} of {checked}");
}

/// `S diag(d + t c) S^-1` for an invertible `S` built from a random matrix
/// (plus a diagonal shift): its eigenvalues are `d_i + t c_i`, so the exact
/// change for `dA = S diag(c) S^-1` is `c_i`.
fn family(r: &[f64], d: &[f64], c: &[f64]) -> ([[f64; NSYS]; NSYS], [[f64; NSYS]; NSYS]) {
    let s = faer::Mat::<f64>::from_fn(NSYS, NSYS, |i, j| {
        r[i * NSYS + j] + if i == j { 4.0 } else { 0.0 }
    });
    let si = s.partial_piv_lu().inverse();
    let build = |v: &[f64]| -> [[f64; NSYS]; NSYS] {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..NSYS).map(|k| s[(i, k)] * v[k] * si[(k, j)]).sum())
        })
    };
    (build(d), build(c))
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn exact_changes_of_similar_diagonal_families(
        r in proptest::collection::vec(-1.0f64..1.0, NSYS * NSYS),
        c in proptest::collection::vec(-1.0f64..1.0, NSYS),
    ) {
        // Well separated eigenvalues -1, -2, ..., -12.
        let d: Vec<f64> = (0..NSYS).map(|i| -1.0 - i as f64).collect();
        let (a, da) = family(&r, &d, &c);
        let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
        proptest::prop_assert_eq!(modes.len(), NSYS);
        let left = left_modes(&a, &modes).unwrap();
        for (m, l) in modes.iter().zip(&left) {
            let k = (-m.value.re - 1.0).round() as usize;
            let got = eigenvalue_change(m, l, &da);
            proptest::prop_assert!(
                (got.re - c[k]).abs() <= 1e-9 && got.im.abs() <= 1e-9,
                "mode {}: {:?} vs {}", k, got, c[k]
            );
        }
    }
}
