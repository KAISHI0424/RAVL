//! T929: the aircraft's pose per animation frame (MODE's `X`, movie.f with
//! camera panning): the mode scaled by `EVNORM` and `EIGENF`, its real part
//! at each frame added to the trim attitude. For plane's and b737's modes
//! the frames equal the scaled closed form (`mode_history` with amplitude
//! `EFAC`) to 1e-12 of the peak, and a zero amplitude gives the trim
//! attitude and no position change at every frame.

mod common;

use common::inputs_of;
use volar_dyn::animation::{EFRAC, evnorm, mode_frames};
use volar_dyn::eigen::{Complex, eigenmodes};
use volar_dyn::modetime::{TimeSettings, mode_history, movie_frames};
use volar_dyn::sysmat::{NSYS, ip, je, sysmat};
use volar_testdata::sys_dump;

const ZERO: Complex = Complex { re: 0.0, im: 0.0 };

#[test]
fn evnorm_scales_the_largest_change_to_efrac() {
    let (refl, refv) = (2.0, 10.0);
    let mut v = [ZERO; NSYS];
    // |w| = 5 over refv = 10 -> 0.5; |theta| = 0.4 over 0.5 -> 0.8 (largest);
    // q = 3 over refv / refl = 5 -> 0.6.
    v[je::W] = Complex { re: 3.0, im: 4.0 };
    v[je::TH] = Complex { re: 0.0, im: -0.4 };
    v[je::Q] = Complex { re: -3.0, im: 0.0 };
    assert!((evnorm(&v, refl, refv) - EFRAC / 0.8).abs() <= 1e-15);
    // Positions count over refl.
    v[je::X] = Complex { re: 4.0, im: 0.0 };
    assert!((evnorm(&v, refl, refv) - EFRAC / 2.0).abs() <= 1e-15);
    // Every state counts: a lone roll rate of 10 over refv / refl = 5.
    let mut c = [ZERO; NSYS];
    c[je::P] = Complex { re: 0.0, im: 10.0 };
    assert!((evnorm(&c, refl, refv) - EFRAC / 2.0).abs() <= 1e-15);
    assert_eq!(evnorm(&[ZERO; NSYS], refl, refv), 1.0);
}

fn check_sample(name: &str) -> usize {
    let st = &sys_dump(name).unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).unwrap();
    let times = movie_frames(&TimeSettings::default()).unwrap();
    let dtr = std::f64::consts::PI / 180.0;
    let trim = [
        inp.parval[ip::PHI] * dtr,
        inp.parval[ip::THE] * dtr,
        inp.parval[ip::PSI] * dtr,
    ];
    let mut n = 0;
    for m in &modes {
        for eigenf in [1.0, 2.5, -0.3] {
            let efac = evnorm(&m.vector, inp.bref * inp.unitl, vee) * eigenf;
            let f = mode_frames(m, &inp.parval, inp.bref, inp.unitl, eigenf, &times);
            let h = mode_history(m, Complex { re: efac, im: 0.0 }, &times);
            assert_eq!(f.len(), times.len());
            let peak = h
                .iter()
                .flat_map(|r| {
                    [
                        r[je::X],
                        r[je::Y],
                        r[je::Z],
                        r[je::PH],
                        r[je::TH],
                        r[je::PS],
                    ]
                })
                .fold(0.0f64, |p, x| p.max(x.abs()))
                .max(trim.iter().fold(0.0f64, |p, x| p.max(x.abs())));
            for ((fr, row), t) in f.iter().zip(&h).zip(&times) {
                assert_eq!(fr.time, *t);
                for (k, j) in [je::X, je::Y, je::Z].into_iter().enumerate() {
                    let want = row[j] / inp.unitl;
                    assert!(
                        (fr.position[k] - want).abs() <= 1e-12 * peak / inp.unitl,
                        "{name} {:?} t {t} pos {k}",
                        m.value
                    );
                }
                for (k, j) in [je::PH, je::TH, je::PS].into_iter().enumerate() {
                    let want = trim[k] + row[j];
                    assert!(
                        (fr.angles[k] - want).abs() <= 1e-12 * peak,
                        "{name} {:?} t {t} angle {k}",
                        m.value
                    );
                }
            }
            // At t = 0 the largest scaled state change is EFRAC |eigenf| of
            // its reference only when the vector's phase puts it on the real
            // axis; it never exceeds it.
            let refl = inp.bref * inp.unitl;
            let first = &h[0];
            for (j, r) in [(je::X, refl), (je::U, vee), (je::TH, 0.5)] {
                assert!(first[j].abs() / r <= EFRAC * eigenf.abs() * (1.0 + 1e-12));
            }
            n += 1;
        }
        // Zero amplitude: trim attitude, no position change.
        for fr in mode_frames(m, &inp.parval, inp.bref, inp.unitl, 0.0, &times) {
            assert_eq!(fr.position, [0.0; 3]);
            assert_eq!(fr.angles, trim);
        }
    }
    n
}

#[test]
fn plane_frames_follow_the_scaled_closed_form() {
    assert!(check_sample("plane") >= 24);
}

#[test]
fn b737_frames_follow_the_scaled_closed_form() {
    assert!(check_sample("b737") >= 24);
}
