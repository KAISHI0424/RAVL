//! T860: the motion of one mode over a movie's frames (`movie_frames` of
//! the `T` menu's settings, `mode_history`), for plane's real and
//! oscillatory modes: the frames are `k DTMOVIE` up to `TMOVIE`, each
//! state equals `Re(a v exp(lambda t))` computed independently to 1e-12
//! of the peak, an oscillatory mode repeats after its period 2 pi / omega
//! scaled by exp(sigma T), and the first frame is `mode_initial_state`.

mod common;

use common::inputs_of;
use volar_dyn::eigen::{Complex, eigenmodes};
use volar_dyn::modetime::{FrameError, MAX_FRAMES, TimeSettings, mode_history, movie_frames};
use volar_dyn::response::{initial_response, mode_initial_state};
use volar_dyn::sysmat::{NSYS, ip, sysmat};
use volar_testdata::sys_dump;

fn peak(rows: &[[f64; NSYS]]) -> f64 {
    rows.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()))
}

#[test]
fn frames_of_the_default_and_other_settings() {
    let f = movie_frames(&TimeSettings::default()).unwrap();
    assert_eq!(f.len(), 201);
    assert_eq!(f[0], 0.0);
    assert_eq!(*f.last().unwrap(), 200.0 * 0.05);
    for (k, t) in f.iter().enumerate() {
        assert_eq!(*t, k as f64 * 0.05);
    }
    let s = |dt, tmax| TimeSettings {
        dt_frame: dt,
        movie_time: tmax,
        ..TimeSettings::default()
    };
    assert_eq!(
        movie_frames(&s(0.3, 1.0)).unwrap(),
        [0.0, 0.3, 0.6, 0.8999999999999999]
    );
    assert_eq!(movie_frames(&s(0.1, 0.3)).unwrap().len(), 4);
    assert_eq!(movie_frames(&s(2.0, 0.0)).unwrap(), [0.0]);
    assert_eq!(movie_frames(&s(0.0, 1.0)), Err(FrameError::Step(0.0)));
    assert_eq!(movie_frames(&s(-0.1, 1.0)), Err(FrameError::Step(-0.1)));
    assert!(matches!(
        movie_frames(&s(f64::NAN, 1.0)),
        Err(FrameError::Step(_))
    ));
    assert_eq!(movie_frames(&s(0.1, -4.0)), Err(FrameError::Length(-4.0)));
    assert!(matches!(
        movie_frames(&s(0.1, f64::INFINITY)),
        Err(FrameError::Length(_))
    ));
    assert!(matches!(
        movie_frames(&s(1e-6, 1.0)),
        Err(FrameError::TooMany(_))
    ));
    assert_eq!(
        movie_frames(&s(1.0, (MAX_FRAMES - 1) as f64))
            .unwrap()
            .len(),
        MAX_FRAMES
    );
}

#[test]
fn plane_modes_follow_the_closed_form() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let times = movie_frames(&TimeSettings::default()).unwrap();
    let (mut real, mut complex) = (0, 0);
    for m in &modes {
        for amp in [Complex { re: 1.0, im: 0.0 }, Complex { re: 0.3, im: -2.0 }] {
            let h = mode_history(m, amp, &times);
            assert_eq!(h.len(), times.len());
            let p = peak(&h);
            // The first frame is the mode's initial state, exactly.
            assert_eq!(h[0], mode_initial_state(m, amp));
            // Independent closed form: Re(v) e^{st} (ar cos - ai sin) ...
            for (t, row) in times.iter().zip(&h) {
                let (l, g) = (m.value, (m.value.re * t).exp());
                let (c, s) = ((l.im * t).cos(), (l.im * t).sin());
                for (x, v) in row.iter().zip(&m.vector) {
                    let want = g
                        * ((amp.re * v.re - amp.im * v.im) * c
                            - (amp.re * v.im + amp.im * v.re) * s);
                    assert!((x - want).abs() <= 1e-12 * p, "{:?} t {t}", l);
                }
            }
            // The matrix exponential's free response agrees, up to the
            // eigenvector residual's drift (checked in T890), here 1e-6.
            let free = initial_response(&a, &h[0], &times[..41]);
            for (x, y) in free.iter().zip(&h) {
                for i in 0..NSYS {
                    assert!((x[i] - y[i]).abs() <= 1e-6 * p.max(peak(&free)));
                }
            }
            if m.value.im.abs() > 1e-9 {
                // After one period the state is the start times exp(sigma T).
                let period = 2.0 * std::f64::consts::PI / m.value.im.abs();
                let later = mode_history(m, amp, &[0.37, 0.37 + period]);
                let g = (m.value.re * period).exp();
                for i in 0..NSYS {
                    assert!(
                        (later[1][i] - g * later[0][i]).abs() <= 1e-12 * peak(&later),
                        "{:?}",
                        m.value
                    );
                }
                complex += 1;
            } else {
                // A real mode keeps its shape: every frame is the first
                // times exp(sigma t) (sign from the amplitude).
                for (t, row) in times.iter().zip(&h) {
                    let g = (m.value.re * t).exp();
                    for i in 0..NSYS {
                        assert!((row[i] - g * h[0][i]).abs() <= 1e-12 * p);
                    }
                }
                real += 1;
            }
        }
    }
    // plane: 3 oscillatory pairs (6 modes) and 2 real modes, two amplitudes.
    assert!(real >= 4 && complex >= 8, "{real} {complex}");
}
