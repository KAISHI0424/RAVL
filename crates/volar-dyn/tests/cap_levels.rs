//! T885: MIL-F-8785C's short-period frequency limits (3.2.2.1.1, figures
//! 1 to 3): every corner and edge of each category's bands gives the
//! level on each side (the boundary itself and the next number past it),
//! the pair level is the worse of frequency and damping (Table IV), and
//! plane's short period (run case 1, its CAP and damping from the system
//! matrix) is rated and pinned.

mod common;

use common::inputs_of;
use volar_dyn::eigen::eigenmodes;
use volar_dyn::hq::{
    AircraftClass as K, Category as C, Level as L, control_anticipation, lift_and_slope,
    load_factor_per_alpha, short_period_frequency_level as freq, short_period_level,
    short_period_pair_level,
};
use volar_dyn::names::{ModeName, mode_infos};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn up(x: f64) -> f64 {
    x.next_up()
}
fn down(x: f64) -> f64 {
    x.next_down()
}

/// The frequency whose CAP at `n_alpha` is `cap`, nudged so that the
/// computed CAP lands on the side `want` says (`>=` or `<=` the limit).
fn omega_at(cap: f64, n_alpha: f64, at_or_above: bool) -> f64 {
    let mut w = (cap * n_alpha).sqrt();
    if at_or_above {
        while w * w / n_alpha < cap {
            w = up(w);
        }
    } else {
        while w * w / n_alpha > cap {
            w = down(w);
        }
    }
    w
}

/// The CAP bands, checked at `n_alpha` 20 (above every floor): each
/// edge's level on both sides.
#[test]
fn cap_bands() {
    // (category, class, Level 1 band, Level 2 band).
    let rows = [
        (C::A, K::I, (0.28, 3.6), (0.16, 10.0)),
        (C::A, K::III, (0.28, 3.6), (0.16, 10.0)),
        (C::B, K::I, (0.085, 3.6), (0.038, 10.0)),
        (C::B, K::IIL, (0.085, 3.6), (0.038, 10.0)),
        (C::C, K::I, (0.16, 3.6), (0.096, 10.0)),
        (C::C, K::IIC, (0.16, 3.6), (0.096, 10.0)),
        (C::C, K::IV, (0.16, 3.6), (0.096, 10.0)),
        (C::C, K::IIL, (0.16, 3.6), (0.096, 10.0)),
        (C::C, K::III, (0.16, 3.6), (0.096, 10.0)),
    ];
    let n = 20.0;
    for (cat, class, l1, l2) in rows {
        let lvl = |cap: f64, above: bool| freq(omega_at(cap, n, above), n, cat, class);
        let ctx = format!("{cat:?} {class:?}");
        assert_eq!(lvl(l1.0, true), L::One, "{ctx}");
        assert_eq!(
            freq(down(omega_at(l1.0, n, true)), n, cat, class),
            L::Two,
            "{ctx}"
        );
        assert_eq!(lvl(l1.1, false), L::One, "{ctx}");
        assert_eq!(
            freq(up(omega_at(l1.1, n, false)), n, cat, class),
            L::Two,
            "{ctx}"
        );
        assert_eq!(lvl(l2.0, true), L::Two, "{ctx}");
        assert_eq!(
            freq(down(omega_at(l2.0, n, true)), n, cat, class),
            L::Worse,
            "{ctx}"
        );
        assert_eq!(lvl(l2.1, false), L::Two, "{ctx}");
        // Over the Level 2 band: Level 3 (no upper Level 3 limit).
        assert_eq!(
            freq(up(omega_at(l2.1, n, false)), n, cat, class),
            L::Three,
            "{ctx}"
        );
        assert_eq!(freq(1e3, n, cat, class), L::Three, "{ctx}");
    }
}

/// The frequency and `n/alpha` floors (Categories A and C), each on both
/// sides, at a CAP of 1 (inside every band).
#[test]
fn frequency_and_n_alpha_floors() {
    // Category A: omega 1.0 (Level 1), 0.6 (Level 2), none for Level 3,
    // at n/alpha 1 to 2 where CAP 1 keeps omega between them.
    for class in [K::I, K::IIL, K::III, K::IV] {
        assert_eq!(freq(1.0, 1.0 / 0.5, C::A, class), L::One);
        assert_eq!(freq(down(1.0), 1.0 / 0.5, C::A, class), L::Two);
        assert_eq!(freq(0.6, 0.6 * 0.6 / 0.2, C::A, class), L::Two);
        assert_eq!(freq(down(0.6), 0.6 * 0.6 / 0.2, C::A, class), L::Three);
        // Category B has no floors.
        assert_eq!(freq(0.3, 0.3 * 0.3 / 0.1, C::B, class), L::One);
    }
    // Category C: (classes, Level 1 omega and n/alpha, Level 2 ...,
    // Level 3 omega).
    let rows = [
        (vec![K::I, K::IIC, K::IV], (0.87, 2.7), (0.6, 1.7), 0.6),
        (vec![K::IIL, K::III], (0.7, 2.0), (0.4, 1.0), 0.0),
    ];
    for (classes, l1, l2, w3) in rows {
        for class in classes {
            let ctx = format!("{class:?}");
            // n/alpha floor of Level 1 at omega 2 (CAP 2/2.7 .. 4/2): in band.
            assert_eq!(freq(2.0, l1.1, C::C, class), L::One, "{ctx}");
            assert_eq!(freq(2.0, down(l1.1), C::C, class), L::Two, "{ctx}");
            // Omega floor of Level 1 at n/alpha 3 (CAP 0.87^2/3 = 0.25).
            assert_eq!(freq(l1.0, 3.0, C::C, class), L::One, "{ctx}");
            assert_eq!(freq(down(l1.0), 3.0, C::C, class), L::Two, "{ctx}");
            // n/alpha floor of Level 2 at omega 1.5 (CAP under 3.6 x 2).
            assert_eq!(freq(1.5, l2.1, C::C, class), L::Two, "{ctx}");
            assert_eq!(freq(1.5, down(l2.1), C::C, class), L::Three, "{ctx}");
            // Omega floor of Level 2 just above its n/alpha floor (CAP
            // 0.19 and 0.13, over 0.096).
            let n2 = l2.1 + 0.2;
            assert_eq!(freq(l2.0, n2, C::C, class), L::Two, "{ctx}");
            assert_eq!(
                freq(down(l2.0), n2, C::C, class),
                if w3 > 0.0 { L::Worse } else { L::Three },
                "{ctx}"
            );
            // Level 3 below n/alpha 1 (the 0.096 line extended).
            assert_eq!(freq(0.7, 0.5, C::C, class), L::Three, "{ctx}");
        }
    }
    // Figure 3's note: omega over 0.6 for Level 3 (Classes I, II-C, IV).
    assert_eq!(freq(0.6, 0.5, C::C, K::I), L::Three);
    assert_eq!(freq(down(0.6), 0.5, C::C, K::I), L::Worse);
    assert_eq!(freq(down(0.6), 0.5, C::C, K::III), L::Three);
    // No lift slope or a negative one: below Level 3.
    assert_eq!(freq(2.0, 0.0, C::A, K::I), L::Worse);
    assert_eq!(freq(2.0, -3.0, C::A, K::I), L::Worse);
}

#[test]
fn the_pair_is_the_worse_of_frequency_and_damping() {
    // Frequency Level 1 (CAP 1, omega 2), damping Level 2 (0.3 in A).
    assert_eq!(short_period_pair_level(0.3, 2.0, 4.0, C::A, K::I), L::Two);
    // Damping Level 1, frequency Level 3 (CAP 12 in A).
    let w = (12.0f64 * 20.0).sqrt();
    assert_eq!(short_period_pair_level(0.7, w, 20.0, C::A, K::I), L::Three);
    assert_eq!(short_period_pair_level(0.7, 2.0, 4.0, C::A, K::I), L::One);
    assert_eq!(short_period_pair_level(0.1, 2.0, 4.0, C::A, K::I), L::Worse);
}

#[test]
fn plane_is_rated() {
    let s = &sys_dump("plane").unwrap()[0];
    assert_eq!(s.run, 1);
    let inp = inputs_of(&s.state);
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(&sysmat(&inp).unwrap().a, vee, inp.bref, inp.unitl).unwrap();
    let (m, info) = modes
        .iter()
        .zip(mode_infos(&modes, vee))
        .find(|(m, i)| i.name == ModeName::ShortPeriod && m.value.im > 0.0)
        .unwrap();
    let w = m.value.re.hypot(m.value.im);
    let (cl, cl_a) = lift_and_slope(&inp);
    let n_alpha = load_factor_per_alpha(cl, cl_a);
    let cap = control_anticipation(w, n_alpha);
    let zeta = info.damping_ratio;
    // tests/data/handling/cap.txt: n/alpha 16.04, omega 9.755, CAP 5.93.
    assert!((cap - 5.931_302_309_5).abs() < 1e-9, "{cap}");
    // CAP between 3.6 and 10: Level 2 in every category.
    let got: Vec<(L, L)> = [C::A, C::B, C::C]
        .into_iter()
        .map(|c| {
            (
                freq(w, n_alpha, c, K::I),
                short_period_pair_level(zeta, w, n_alpha, c, K::I),
            )
        })
        .collect();
    let damp: Vec<L> = [C::A, C::B, C::C]
        .into_iter()
        .map(|c| short_period_level(zeta, c))
        .collect();
    assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [L::Two; 3]);
    for ((f, pair), d) in got.iter().zip(&damp) {
        assert_eq!(*pair, (*f).max(*d));
    }
    // Damping 0.723: Level 1 in every category, so the pair is Level 2.
    assert!((zeta - 0.723_308_709_3).abs() < 1e-9, "{zeta}");
    assert_eq!(damp, [L::One; 3]);
    assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>(), [L::Two; 3]);
}
