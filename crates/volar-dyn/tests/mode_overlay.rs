//! T899: MODE's `D` command (eigenvalue overlay) replayed on a recorded
//! AVL 3.52 session (`tests/data/modeoverlay`, see its README): the text
//! equals AVL's byte for byte from MODE's entry to the blank line that
//! leaves it, and the overlay's data is `read_eig_file` of the file.

use volar_dyn::eigen::read_eig_file;
use volar_dyn::modemenu::{
    MODE_PROMPT, NameMissing, Overlay, default_eig_name, mode_entry_line, mode_menu,
    overlay_command,
};
use volar_io::case::{RunFile, load};
use volar_io::userio::askc_split;
use volar_testdata::{runs_dir, workspace_root};

fn read_in_runs(name: &str) -> std::io::Result<String> {
    std::fs::read_to_string(runs_dir().join(name))
}

#[test]
fn plane_overlay_session() {
    let dir = workspace_root().join("tests/data/modeoverlay");
    let keys = std::fs::read_to_string(dir.join("plane-overlay.keys")).unwrap();
    let log = std::fs::read_to_string(dir.join("plane-overlay.log")).unwrap();
    let case = load(&runs_dir().join("plane.avl")).unwrap();
    let RunFile::Read { tables, .. } = case.run else {
        panic!("plane has a .run file");
    };
    let units = volar_io::run::tables::UnitNames::from_mass(case.mass.as_ref().unwrap());
    let parval = &tables.parval[..tables.nrun];
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("mode"));
    let mut text = mode_entry_line(&units);
    let mut ov = Overlay::default();
    let mut states = Vec::new();
    loop {
        text.push_str(&mode_menu(parval, &units, 0, false));
        text.push_str(MODE_PROMPT);
        let (com, _) = askc_split(lines.next().unwrap());
        if com == "    " {
            break;
        }
        assert_eq!(com, "D   ");
        // AVL was started as `avl plane`.
        text.push_str(&overlay_command(&mut ov, "plane", &mut lines, read_in_runs).unwrap());
        states.push((ov.on, ov.file.clone()));
    }
    let start = log.find(" AVL   c>  ").unwrap() + " AVL   c>  ".len();
    let got = &log[start..(start + text.len()).min(log.len())];
    if got != text {
        let k = got
            .bytes()
            .zip(text.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(text.len()));
        panic!(
            "differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
            &got[k.saturating_sub(300)..(k + 80).min(got.len())],
            &text[k.saturating_sub(300)..(k + 80).min(text.len())]
        );
    }
    assert!(log[start + text.len()..].starts_with("\n AVL   c>  "));
    let bad = "../../../tests/data/modeoverlay/bad.eig";
    let want = [
        (true, "plane.eig"),
        (false, "plane.eig"),
        (false, bad),
        (false, "missing.eig"),
        (false, "missing.eig"),
        (true, "supra.eig"),
        (false, "supra.eig"),
    ];
    let got: Vec<(bool, &str)> = states.iter().map(|(o, f)| (*o, f.as_str())).collect();
    assert_eq!(got, want);
    // Switching off keeps the last file's data.
    let supra = read_eig_file(&read_in_runs("supra.eig").unwrap()).unwrap();
    assert_eq!(ov.data, Some(supra));
}

#[test]
fn read_error_keeps_what_was_read() {
    let mut ov = Overlay::default();
    let bad = "../../../tests/data/modeoverlay/bad.eig";
    let text = overlay_command(&mut ov, "plane", &mut [bad].into_iter(), read_in_runs).unwrap();
    assert!(text.ends_with(" File READ error\n"));
    assert!(!ov.on);
    let data = ov.data.unwrap();
    assert!(data.read_error);
    assert_eq!(data.runs[0].len(), 1);
    assert_eq!((data.runs[0][0].re, data.runs[0][0].im), (-0.5, 1.0));
}

#[test]
fn default_names_and_refusals() {
    assert_eq!(default_eig_name("plane"), "plane.eig");
    assert_eq!(default_eig_name("plane.avl"), "plane.eig");
    assert_eq!(default_eig_name("x.y.avl"), "x.eig");
    // AVL looks at the whole name: a folder with a dot cuts it there.
    assert_eq!(default_eig_name("../b737.avl"), ".eig");
    // A short file: AVL stops; VOLAR reports a read error.
    let mut ov = Overlay::default();
    let text = overlay_command(&mut ov, "x", &mut [""].into_iter(), |_| {
        Ok("one\ntwo\n".into())
    })
    .unwrap();
    assert_eq!(
        text,
        " Enter eigenvalue data filename: x.eig\n File READ error\n"
    );
    // No line for the name.
    let mut ov = Overlay::default();
    assert_eq!(
        overlay_command(&mut ov, "x", &mut std::iter::empty(), read_in_runs),
        Err(NameMissing)
    );
    // Off again without reading anything.
    let mut ov = Overlay {
        on: true,
        ..Overlay::default()
    };
    let text = overlay_command(&mut ov, "x", &mut std::iter::empty(), |_| unreachable!()).unwrap();
    assert_eq!(text, " Overlay plotting disabled\n");
    assert!(!ov.on);
}
