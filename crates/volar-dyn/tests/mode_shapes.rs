//! T873: mode shapes for display, on the 312 modes of the 39 sample run
//! cases: the shapes of VOLAR's eigenvectors equal the shapes of the
//! vectors AVL printed in its session logs, within what AVL's printed
//! digits allow (each component's half unit plus the 2e-4 of the largest
//! component T848 found between the two vector sets); a vector scaled by
//! any complex factor has the same shape; the reference state is exactly
//! 1.

mod common;

use common::{ROWS, inputs_of, logged, printed_half_unit};
use proptest::prelude::*;
use volar_dyn::eigen::{Complex, Mode, eigenmodes};
use volar_dyn::names::{ModeName, mode_infos, mode_shape, shape_scale};
use volar_dyn::sysmat::{NSYS, ip, je, sysmat};
use volar_testdata::{SYS_CASES, sys_dump};

#[test]
fn shapes_equal_avls_within_its_printed_digits() {
    let (mut checked, mut skipped) = (0, 0);
    for name in SYS_CASES {
        let dumps = sys_dump(name).unwrap();
        for l in logged(name) {
            let s = dumps.iter().find(|d| d.run == l.ir).unwrap();
            let inp = inputs_of(&s.state);
            let vee = inp.parval[ip::VEE];
            let ours = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
            let infos = mode_infos(&ours, vee);
            for (k, w) in l.modes.iter().enumerate() {
                let what = format!("{name} run {} mode {}", l.ir, k + 1);
                let (i, m) = ours
                    .iter()
                    .enumerate()
                    .min_by(|(_, x), (_, y)| {
                        let d = |m: &Mode| (m.value.re - w.value.re).hypot(m.value.im - w.value.im);
                        d(x).total_cmp(&d(y))
                    })
                    .unwrap();
                let n = infos[i].name;
                let (Some(mine), Some(theirs)) = (mode_shape(m, n, vee), mode_shape(w, n, vee))
                else {
                    panic!("{what}: the reference state does not move");
                };
                let rf = mine.reference;
                assert_eq!(mine.ratios[rf], Complex { re: 1.0, im: 0.0 });
                // Printed uncertainty of each of AVL's components.
                let big = w
                    .vector
                    .iter()
                    .map(|u| u.re.hypot(u.im))
                    .fold(0.0, f64::max);
                let col = |j: usize| {
                    ROWS.iter()
                        .find_map(|r| r.iter().position(|&x| x == j))
                        .unwrap()
                };
                let delta = |j: usize| {
                    let u = w.vector[j];
                    printed_half_unit(u.re, col(j)).max(printed_half_unit(u.im, col(j)))
                        * 2f64.sqrt()
                        + 2e-4 * big
                };
                let wr = w.vector[rf].re.hypot(w.vector[rf].im);
                // A reference state within twice its printed uncertainty says
                // nothing about the ratios (11 of the 312 modes).
                if wr < 2.0 * delta(rf) {
                    skipped += 1;
                    continue;
                }
                let size = w.value.re.hypot(w.value.im);
                for j in 0..NSYS {
                    let f = shape_scale(j, size, vee) / shape_scale(rf, size, vee);
                    let raw = theirs.amplitude(j) / f;
                    let tol = f * (delta(j) + raw * delta(rf)) / (wr - delta(rf));
                    let d = (mine.ratios[j].re - theirs.ratios[j].re)
                        .hypot(mine.ratios[j].im - theirs.ratios[j].im);
                    assert!(
                        d <= tol,
                        "{what} ({n:?}): state {j}: {:?} vs AVL {:?} (tol {tol:e})",
                        mine.ratios[j],
                        theirs.ratios[j]
                    );
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked + skipped, 312);
    assert!(
        checked >= 300,
        "only {checked} modes checked ({skipped} skipped)"
    );
    eprintln!("checked {checked}, skipped {skipped}");
}

#[test]
fn references_follow_the_mode_names() {
    let m = Mode {
        value: volar_dyn::eigen::Eigenvalue { re: -1.0, im: 2.0 },
        vector: std::array::from_fn(|j| Complex {
            re: 1.0 + j as f64,
            im: 0.5,
        }),
    };
    for (n, r) in [
        (ModeName::ShortPeriod, je::TH),
        (ModeName::Phugoid, je::TH),
        (ModeName::DutchRoll, je::PH),
        (ModeName::Roll, je::PH),
        (ModeName::Spiral, je::PH),
    ] {
        let s = mode_shape(&m, n, 30.0).unwrap();
        assert_eq!(s.reference, r);
        assert_eq!((s.amplitude(r), s.phase_degrees(r)), (1.0, 0.0));
    }
    let mut still = m.clone();
    still.vector[je::PH] = Complex { re: 0.0, im: 0.0 };
    assert!(mode_shape(&still, ModeName::Roll, 30.0).is_none());
    // Speeds per V, rates per |lambda|, positions per V / |lambda|.
    let s = mode_shape(&m, ModeName::Phugoid, 30.0).unwrap();
    let size = 5f64.sqrt();
    let th = Complex {
        re: 1.0 + je::TH as f64,
        im: 0.5,
    };
    let want = |j: usize, f: f64| {
        let c = m.vector[j];
        let d = th.re * th.re + th.im * th.im;
        (
            (c.re * th.re + c.im * th.im) / d * f,
            (c.im * th.re - c.re * th.im) / d * f,
        )
    };
    for (j, f) in [
        (je::U, 1.0 / 30.0),
        (je::Q, 1.0 / size),
        (je::X, size / 30.0),
        (je::PS, 1.0),
    ] {
        let (re, im) = want(j, f);
        assert!(
            (s.ratios[j].re - re).abs() <= 1e-15 && (s.ratios[j].im - im).abs() <= 1e-15,
            "state {j}"
        );
    }
}

/// T3093: every ratio is finite however small the eigenvalue is; at exactly
/// zero the rates and the positions have none left.
#[test]
fn a_shape_near_zero_is_finite() {
    for (rf, rate, name) in [
        (je::TH, je::Q, ModeName::ShortPeriod),
        (je::PH, je::P, ModeName::Roll),
    ] {
        for re in [-1e-30, 1e-30, -1e-300, 1e-300, 1e-310, 5e-324, 0.0, -0.0] {
            let mut vector = [Complex { re: 0.25, im: 0.0 }; NSYS];
            vector[rf].re = 0.5;
            for j in [je::P, je::Q, je::R] {
                vector[j].re = 0.5 * re;
            }
            let value = volar_dyn::eigen::Eigenvalue { re, im: 0.0 };
            let s = mode_shape(&Mode { value, vector }, name, 50.0).unwrap();
            for j in 0..NSYS {
                assert!(s.amplitude(j).is_finite(), "{re}: state {j}");
                assert!(s.phase_degrees(j).is_finite(), "{re}: state {j}");
            }
            // The rate over |lambda| is the angle it turns, with its sign.
            let want = if re.abs() < 1e-308 { 0.0 } else { re.signum() };
            assert!((s.ratios[rate].re - want).abs() <= 1e-15, "{re}");
            assert!(s.amplitude(je::X) <= 1e-30, "{re}");
            assert!((s.ratios[je::W].re - 0.25 / 50.0 / 0.5).abs() <= 1e-15);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any complex scale of the vector gives the same shape.
    #[test]
    fn shapes_ignore_the_vectors_scale(
        case in 0usize..39, mode in 0usize..8, sr in -10.0f64..10.0, si in -10.0f64..10.0,
    ) {
        prop_assume!(sr.hypot(si) > 1e-3);
        let all: Vec<_> = SYS_CASES.iter().flat_map(|n| sys_dump(n).unwrap()).collect();
        let inp = inputs_of(&all[case].state);
        let vee = inp.parval[ip::VEE];
        let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
        prop_assume!(mode < modes.len());
        let n = mode_infos(&modes, vee)[mode].name;
        let m = &modes[mode];
        let mut scaled = m.clone();
        for c in &mut scaled.vector {
            *c = Complex { re: sr * c.re - si * c.im, im: sr * c.im + si * c.re };
        }
        let (a, b) = (mode_shape(m, n, vee).unwrap(), mode_shape(&scaled, n, vee).unwrap());
        for j in 0..NSYS {
            let d = (a.ratios[j].re - b.ratios[j].re).hypot(a.ratios[j].im - b.ratios[j].im);
            prop_assert!(d <= 1e-12 * a.amplitude(j).max(1.0), "state {}: {:?} vs {:?}", j, a.ratios[j], b.ratios[j]);
        }
    }
}
