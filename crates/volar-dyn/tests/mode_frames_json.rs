//! T1009: animation frames and path points as JSON (feature `serde`):
//! plane's frames of every mode, panning on and off, round-trip bit for
//! bit, and the field names are pinned.

#![cfg(feature = "serde")]

mod common;

use common::inputs_of;
use volar_dyn::animation::{ModeFrame, PathPoint, baseline_path, mode_frames, moving_mode_frames};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::modetime::{TimeSettings, movie_frames};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn bits(f: &ModeFrame) -> Vec<u64> {
    [f.time]
        .iter()
        .chain(&f.position)
        .chain(&f.angles)
        .map(|v| v.to_bits())
        .collect()
}

#[test]
fn plane_frames_round_trip() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let times = movie_frames(&TimeSettings::default()).unwrap();
    let mut n = 0;
    for m in &modes {
        for frames in [
            mode_frames(m, &inp.parval, inp.bref, inp.unitl, 1.5, &times),
            moving_mode_frames(
                m,
                &inp.parval,
                inp.bref,
                inp.cref,
                inp.unitl,
                -1.0,
                0.05,
                201,
            ),
        ] {
            let text = serde_json::to_string(&frames).unwrap();
            let back: Vec<ModeFrame> = serde_json::from_str(&text).unwrap();
            assert_eq!(back.len(), frames.len());
            for (x, y) in back.iter().zip(&frames) {
                assert_eq!(bits(x), bits(y));
            }
            n += frames.len();
        }
    }
    assert!(modes.len() >= 8);
    assert_eq!(n, modes.len() * (times.len() + 201));
    let path = baseline_path(&inp.parval, inp.bref, inp.cref, inp.unitl, 0.05, 50);
    let text = serde_json::to_string(&path).unwrap();
    let back: Vec<PathPoint> = serde_json::from_str(&text).unwrap();
    assert_eq!(back, path);
}

#[test]
fn field_names_are_pinned() {
    let f = ModeFrame {
        time: 0.5,
        position: [1.0, -2.0, 0.25],
        angles: [0.0, 0.1, -3.0],
    };
    assert_eq!(
        serde_json::to_string(&f).unwrap(),
        r#"{"time":0.5,"position":[1.0,-2.0,0.25],"angles":[0.0,0.1,-3.0]}"#
    );
    let p = PathPoint {
        time: 1.0,
        position: [0.0; 3],
        angles: [0.5; 3],
    };
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        r#"{"time":1.0,"position":[0.0,0.0,0.0],"angles":[0.5,0.5,0.5]}"#
    );
    // A missing field is refused.
    assert!(serde_json::from_str::<ModeFrame>(r#"{"time":0.5,"position":[1,2,3]}"#).is_err());
}
