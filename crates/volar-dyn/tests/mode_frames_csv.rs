//! T1008: animation frames as CSV for the GUI (`frames_csv`,
//! `read_frames_csv`): every mode of plane, panning on and off, round-trips
//! bit for bit, and wrong input gives its exact message.

mod common;

use common::inputs_of;
use volar_dyn::animation::{
    FRAMES_CSV_HEADER, FramesCsvError, ModeFrame, frames_csv, mode_frames, moving_mode_frames,
    read_frames_csv,
};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::modetime::{TimeSettings, movie_frames};
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn same_bits(a: &[ModeFrame], b: &[ModeFrame]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        let bits = |f: &ModeFrame| {
            [f.time]
                .iter()
                .chain(&f.position)
                .chain(&f.angles)
                .map(|v| v.to_bits())
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(x), bits(y));
    }
}

#[test]
fn plane_frames_round_trip() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let times = movie_frames(&TimeSettings::default()).unwrap();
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
            let csv = frames_csv(&frames);
            assert!(csv.starts_with("time,x,y,z,phi,theta,psi\n"));
            assert_eq!(csv.lines().count(), frames.len() + 1);
            same_bits(&read_frames_csv(&csv).unwrap(), &frames);
            same_bits(
                &read_frames_csv(&csv.replace('\n', "\r\n")).unwrap(),
                &frames,
            );
            same_bits(&read_frames_csv(csv.trim_end()).unwrap(), &frames);
        }
    }
    assert!(read_frames_csv(&frames_csv(&[])).unwrap().is_empty());
}

#[test]
fn exact_errors() {
    let h = FRAMES_CSV_HEADER;
    let msg = |t: &str| read_frames_csv(t).unwrap_err().to_string();
    assert_eq!(
        msg("time,x,y,z\n"),
        "line 1: expected the header \"time,x,y,z,phi,theta,psi\", found \"time,x,y,z\""
    );
    assert_eq!(
        msg(""),
        "line 1: expected the header \"time,x,y,z,phi,theta,psi\", found \"\""
    );
    assert_eq!(
        msg(&format!("{h}\n0,1,2,3,4,5,6\n0.1,1,2\n")),
        "line 3: 3 fields, expected 7"
    );
    assert_eq!(
        msg(&format!("{h}\n0,1,2,3,4,5,6,7\n")),
        "line 2: 8 fields, expected 7"
    );
    assert_eq!(
        msg(&format!("{h}\n0,1,2,x3,4,5,6\n")),
        "line 2, column 4: \"x3\" is not a number"
    );
    assert_eq!(msg(&format!("{h}\n\n")), "line 2: 1 fields, expected 7");
    assert_eq!(
        read_frames_csv(&format!("{h}\n0,1,2,3,4,5,\n")),
        Err(FramesCsvError::Number {
            line: 2,
            column: 7,
            text: String::new()
        })
    );
    // Rust's parser takes inf and NaN; they round-trip too.
    let f = read_frames_csv(&format!("{h}\n0,inf,NaN,-0.0,1e300,5e-324,6\n")).unwrap();
    assert_eq!(f[0].position[0], f64::INFINITY);
    assert!(f[0].position[1].is_nan());
    assert!(f[0].position[2].is_sign_negative());
    same_bits(&read_frames_csv(&frames_csv(&f)).unwrap()[..], &f);
}
