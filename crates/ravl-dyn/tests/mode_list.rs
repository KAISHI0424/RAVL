//! T848: the mode listing MODE prints after `N` (`EIGLST`), against every
//! listing in the reference session logs of the 9 samples with a mass file
//! (39 run cases, 312 modes). The writer reprints AVL's own numbers byte
//! for byte; RAVL's eigenvectors (from SYSMAT fed `sys.txt`'s inputs)
//! equal AVL's printed ones after one complex scale per mode (EISPACK
//! leaves its vectors unscaled), to AVL's printed digits plus 2e-4 of the
//! mode's largest component, and its eigenvalues to the printed digits.

mod common;

use common::{ROWS, inputs_of, logged, printed_half_unit};
use ravl_dyn::eigen::{Mode, eigenmodes};
use ravl_dyn::listing::mode_list;
use ravl_dyn::sysmat::{ip, sysmat};
use ravl_testdata::{SYS_CASES, sys_dump};

#[test]
fn avls_numbers_reprint_byte_for_byte() {
    let (mut cases, mut modes) = (0, 0);
    for name in SYS_CASES {
        for l in logged(name) {
            let got = mode_list(l.ir, &l.title, &l.modes);
            for (g, w) in got.lines().zip(l.text.lines()) {
                assert_eq!(g, w, "{name} run {}", l.ir);
            }
            assert_eq!(got, l.text, "{name} run {}", l.ir);
            cases += 1;
            modes += l.modes.len();
        }
    }
    assert_eq!((cases, modes), (39, 312));
}

#[test]
fn ravls_vectors_equal_avls_up_to_scale() {
    let (mut checked, mut worst) = (0, 0.0f64);
    for name in SYS_CASES {
        let dumps = sys_dump(name).unwrap();
        for l in logged(name) {
            let s = dumps.iter().find(|d| d.run == l.ir).unwrap();
            let inp = inputs_of(&s.state);
            let a = sysmat(&inp).unwrap().a;
            let ours = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
            for (k, w) in l.modes.iter().enumerate() {
                let what = format!("{name} run {} mode {}", l.ir, k + 1);
                let size = w.value.re.hypot(w.value.im);
                let m = ours
                    .iter()
                    .min_by(|x, y| {
                        let d = |m: &Mode| (m.value.re - w.value.re).hypot(m.value.im - w.value.im);
                        d(x).total_cmp(&d(y))
                    })
                    .unwrap();
                let d = (m.value.re - w.value.re).hypot(m.value.im - w.value.im);
                assert!(
                    d <= 1e-5 * size,
                    "{what}: eigenvalue {:?} vs AVL {:?}",
                    m.value,
                    w.value
                );
                // The complex scale s minimising |s v - w|.
                let (mut nr, mut ni, mut dd) = (0.0, 0.0, 0.0);
                for (v, u) in m.vector.iter().zip(&w.vector) {
                    nr += v.re * u.re + v.im * u.im;
                    ni += v.re * u.im - v.im * u.re;
                    dd += v.re * v.re + v.im * v.im;
                }
                let (sr, si) = (nr / dd, ni / dd);
                let big = w
                    .vector
                    .iter()
                    .map(|u| u.re.hypot(u.im))
                    .fold(0.0, f64::max);
                for row in &ROWS {
                    for (c, &j) in row.iter().enumerate() {
                        let (v, u) = (m.vector[j], w.vector[j]);
                        let (gr, gi) = (sr * v.re - si * v.im, sr * v.im + si * v.re);
                        for (g, a) in [(gr, u.re), (gi, u.im)] {
                            let off = (g - a).abs() - printed_half_unit(a, c);
                            worst = worst.max(off / big);
                            assert!(
                                off <= 2e-4 * big,
                                "{what}: state {j}: {g:e} vs AVL {a:e} (largest {big})"
                            );
                        }
                    }
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 312);
    eprintln!("worst {worst:e} of the largest component beyond the printed digits");
}
