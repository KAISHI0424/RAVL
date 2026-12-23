//! T866: left eigenvectors and participation factors of SYSMAT's system
//! for every run case of the 9 samples with `sys.txt` dumps:
//! `w^H A = lambda w^H`, `w^H v_j = 0` for the other modes, `w^H v = 1`,
//! and participation factors that add up to 1.

// Index loops kept: they read like the matrix formulas they check.
#![allow(clippy::needless_range_loop)]

use volar_dyn::eigen::{Complex, eigenmodes, left_modes};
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

/// `w^H x` for complex vectors.
fn dot_h(w: &[Complex; NSYS], x: &[Complex; NSYS]) -> (f64, f64) {
    w.iter().zip(x).fold((0.0, 0.0), |(r, i), (w, x)| {
        (r + w.re * x.re + w.im * x.im, i + w.re * x.im - w.im * x.re)
    })
}

fn norm(x: &[Complex; NSYS]) -> f64 {
    x.iter()
        .map(|c| c.re * c.re + c.im * c.im)
        .sum::<f64>()
        .sqrt()
}

#[test]
fn left_eigenvectors_of_every_sample_run_case() {
    let (mut seen, mut worst_res, mut worst_orth, mut worst_sum) = (0, 0.0f64, 0.0f64, 0.0f64);
    for name in SYS_CASES {
        for s in sys_dump(name).unwrap() {
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let (vee, bref, unitl) = (inp.parval[ip::VEE], inp.bref, inp.unitl);
            let modes = eigenmodes(&a, vee, bref, unitl).unwrap();
            let left = left_modes(&a, &modes).unwrap();
            assert_eq!(left.len(), modes.len());
            let anorm = a.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
            for (i, (m, l)) in modes.iter().zip(&left).enumerate() {
                let what = format!("{name} run {} mode {i}", s.run);
                let wn = norm(&l.vector);
                // w^H A - lambda w^H, column by column.
                let mut res = 0.0f64;
                for j in 0..NSYS {
                    let (mut re, mut im) = (0.0, 0.0);
                    for (k, w) in l.vector.iter().enumerate() {
                        re += w.re * a[k][j];
                        im -= w.im * a[k][j];
                    }
                    let (lr, li, wr, wi) =
                        (m.value.re, m.value.im, l.vector[j].re, -l.vector[j].im);
                    re -= lr * wr - li * wi;
                    im -= lr * wi + li * wr;
                    res = res.max(re.hypot(im));
                }
                let rel = res / (anorm * wn);
                assert!(rel <= 1e-10, "{what}: residual {rel:e}");
                worst_res = worst_res.max(rel);
                // Normalization and orthogonality to the other modes.
                let (dr, di) = dot_h(&l.vector, &m.vector);
                assert!(
                    (dr - 1.0).abs() <= 1e-12 && di.abs() <= 1e-12,
                    "{what}: w^H v = {dr} {di}"
                );
                for (j, other) in modes.iter().enumerate().filter(|&(j, _)| j != i) {
                    let (r, im) = dot_h(&l.vector, &other.vector);
                    let o = r.hypot(im) / wn;
                    assert!(o <= 1e-10, "{what}: w^H v_{j} = {o:e}");
                    worst_orth = worst_orth.max(o);
                }
                // Participation factors add up to 1.
                let (sr, si) = l
                    .participation
                    .iter()
                    .fold((0.0, 0.0), |(r, i), p| (r + p.re, i + p.im));
                let scale = l
                    .participation
                    .iter()
                    .map(|p| p.re.hypot(p.im))
                    .sum::<f64>()
                    .max(1.0);
                let e = (sr - 1.0).hypot(si) / scale;
                assert!(e <= 1e-12, "{what}: participation sum {sr} {si}");
                worst_sum = worst_sum.max(e);
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 312);
    eprintln!("residual {worst_res:e}, orthogonality {worst_orth:e}, sum {worst_sum:e}");
}

#[test]
fn a_diagonal_system_has_unit_participation_on_its_own_state() {
    // A diagonal (decoupled) system: each mode lives in one state only, so
    // its left and right eigenvectors are both that unit vector.
    let mut a = [[0.0; NSYS]; NSYS];
    for (i, row) in a.iter_mut().enumerate() {
        row[i] = -1.0 - i as f64;
    }
    let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
    assert_eq!(modes.len(), NSYS);
    let left = left_modes(&a, &modes).unwrap();
    for (m, l) in modes.iter().zip(&left) {
        let k = (-m.value.re - 1.0).round() as usize;
        for (j, p) in l.participation.iter().enumerate() {
            let want = if j == k { 1.0 } else { 0.0 };
            assert!(
                (p.re - want).abs() <= 1e-15 && p.im.abs() <= 1e-15,
                "state {j} of mode {k}: {p:?}"
            );
        }
    }
}

#[test]
fn a_rotation_pair_has_conjugate_left_vectors() {
    // An undamped oscillator in states 0 and 1 (lambda = +-2i) and fast real
    // decays elsewhere: the pair's left vectors are conjugates, and each
    // oscillator state takes half the mode.
    let mut a = [[0.0; NSYS]; NSYS];
    a[0][1] = 2.0;
    a[1][0] = -2.0;
    for (i, row) in a.iter_mut().enumerate().skip(2) {
        row[i] = -3.0 - i as f64;
    }
    let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
    let left = left_modes(&a, &modes).unwrap();
    let pair: Vec<usize> = (0..modes.len())
        .filter(|&i| modes[i].value.im != 0.0)
        .collect();
    assert_eq!(pair.len(), 2);
    let (p, q) = (&left[pair[0]], &left[pair[1]]);
    for k in 0..NSYS {
        assert!((p.vector[k].re - q.vector[k].re).abs() <= 1e-14);
        assert!((p.vector[k].im + q.vector[k].im).abs() <= 1e-14);
    }
    for l in [p, q] {
        for c in &l.participation[..2] {
            assert!((c.re - 0.5).abs() <= 1e-14 && c.im.abs() <= 1e-14, "{c:?}");
        }
        assert!(
            l.participation[2..]
                .iter()
                .all(|c| c.re.abs() <= 1e-14 && c.im.abs() <= 1e-14)
        );
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    /// Random 12x12 matrices: every left vector is normalised against its
    /// mode, orthogonal to the other modes, and the participation factors
    /// add up to 1.
    #[test]
    fn random_matrices_left_vectors(
        r in proptest::collection::vec(-1.0f64..1.0, NSYS * NSYS),
    ) {
        let a: [[f64; NSYS]; NSYS] =
            std::array::from_fn(|i| std::array::from_fn(|j| r[i * NSYS + j]));
        let modes = eigenmodes(&a, 1.0, 1.0, 1.0).unwrap();
        let left = left_modes(&a, &modes).unwrap();
        for (i, (m, l)) in modes.iter().zip(&left).enumerate() {
            let (dr, di) = dot_h(&l.vector, &m.vector);
            proptest::prop_assert!((dr - 1.0).abs() <= 1e-12 && di.abs() <= 1e-12);
            let wn = norm(&l.vector);
            for other in modes.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, o)| o) {
                let (r, im) = dot_h(&l.vector, &other.vector);
                proptest::prop_assert!(r.hypot(im) / wn <= 1e-10, "{:e}", r.hypot(im) / wn);
            }
            let (sr, si) = l
                .participation
                .iter()
                .fold((0.0, 0.0), |(r, i), p| (r + p.re, i + p.im));
            let scale = l.participation.iter().map(|p| p.re.hypot(p.im)).sum::<f64>().max(1.0);
            proptest::prop_assert!((sr - 1.0).hypot(si) / scale <= 1e-12);
        }
    }
}
