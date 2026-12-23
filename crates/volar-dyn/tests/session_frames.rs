//! T1010: every mode's animation frames for a MODE session in one call
//! (`session_frames`): for plane and b737, with the default and changed
//! `T` settings, each mode's frames equal `mode_frames` at the settings'
//! movie frames with `EIGENF` 1 bit for bit; no modes give an empty list;
//! invalid settings give `movie_frames`' error.

mod common;

use common::inputs_of;
use volar_dyn::animation::{mode_frames, session_frames};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::modemenu::ModeSession;
use volar_dyn::modetime::{FrameError, TimeSettings, movie_frames};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

#[test]
fn frames_of_every_mode() {
    for name in ["plane", "b737"] {
        let st = &sys_dump(name).unwrap()[0];
        let inp = inputs_of(&st.state);
        let a = sysmat(&inp).unwrap().a;
        let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
        for (dt, tmax) in [(0.05, 10.0), (0.2, 3.0), (1.0, 0.0)] {
            let mut s = ModeSession::default();
            s.time.settings = TimeSettings {
                dt_frame: dt,
                movie_time: tmax,
                ..TimeSettings::default()
            };
            let times = movie_frames(&s.time.settings).unwrap();
            let all = session_frames(&s, &modes, &inp.parval, inp.bref, inp.unitl).unwrap();
            assert_eq!(all.len(), modes.len());
            for (m, frames) in modes.iter().zip(&all) {
                assert_eq!(
                    frames,
                    &mode_frames(m, &inp.parval, inp.bref, inp.unitl, 1.0, &times)
                );
                assert_eq!(frames.len(), times.len());
            }
            assert!(
                session_frames(&s, &[], &inp.parval, inp.bref, inp.unitl)
                    .unwrap()
                    .is_empty()
            );
        }
    }
}

#[test]
fn invalid_settings_are_refused() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let mut s = ModeSession::default();
    s.time.settings.dt_frame = 0.0;
    assert_eq!(
        session_frames(&s, &[], &inp.parval, inp.bref, inp.unitl),
        Err(FrameError::Step(0.0))
    );
    s.time.settings.dt_frame = 0.1;
    s.time.settings.movie_time = -1.0;
    assert_eq!(
        session_frames(&s, &[], &inp.parval, inp.bref, inp.unitl),
        Err(FrameError::Length(-1.0))
    );
}
