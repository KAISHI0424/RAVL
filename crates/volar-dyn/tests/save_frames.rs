//! T1011: MODE's `G` movie toggle for the GUI (`save_session_frames`):
//! with `lsvmov` on, plane's frames of every mode go to
//! `<name>_mode<k>.csv` holding exactly `frames_csv`; off, nothing is
//! written; an unwritable folder gives the OS message with the path.

mod common;

use common::inputs_of;
use std::path::PathBuf;
use volar_dyn::animation::{frames_csv, read_frames_csv, save_session_frames, session_frames};
use volar_dyn::eigen::eigenmodes;
use volar_dyn::modemenu::ModeSession;
use volar_dyn::sysmat::{ip, sysmat};
use volar_testdata::sys_dump;

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "volar-save-frames-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn plane_frames_go_to_one_file_per_mode() {
    let st = &sys_dump("plane").unwrap()[0];
    let inp = inputs_of(&st.state);
    let a = sysmat(&inp).unwrap().a;
    let modes = eigenmodes(&a, inp.parval[ip::VEE], inp.bref, inp.unitl).unwrap();
    let mut s = ModeSession::default();
    let frames = session_frames(&s, &modes, &inp.parval, inp.bref, inp.unitl).unwrap();

    let off = temp_dir("off");
    assert_eq!(save_session_frames(&s, &off, "plane", &frames), Ok(vec![]));
    assert_eq!(std::fs::read_dir(&off).unwrap().count(), 0);

    s.lsvmov = true;
    let on = temp_dir("on");
    let paths = save_session_frames(&s, &on, "plane", &frames).unwrap();
    assert_eq!(paths.len(), modes.len());
    for (k, (p, f)) in paths.iter().zip(&frames).enumerate() {
        assert_eq!(p, &on.join(format!("plane_mode{}.csv", k + 1)));
        let text = std::fs::read_to_string(p).unwrap();
        assert_eq!(text, frames_csv(f));
        assert_eq!(&read_frames_csv(&text).unwrap(), f);
    }
    assert_eq!(std::fs::read_dir(&on).unwrap().count(), modes.len());
    std::fs::remove_dir_all(&on).unwrap();
    std::fs::remove_dir_all(&off).unwrap();
}

#[test]
fn unwritable_folder_names_the_path() {
    let s = ModeSession {
        lsvmov: true,
        ..ModeSession::default()
    };
    let d = temp_dir("missing");
    std::fs::remove_dir_all(&d).unwrap();
    let frames = vec![Vec::new()];
    let err = save_session_frames(&s, &d, "x", &frames).unwrap_err();
    let path = d.join("x_mode1.csv");
    let os = std::fs::write(&path, "").unwrap_err().to_string();
    assert_eq!(err, format!("{os}: {}", path.display()));
    // No modes: nothing to write, even into a missing folder.
    assert_eq!(save_session_frames(&s, &d, "x", &[]), Ok(vec![]));
}
