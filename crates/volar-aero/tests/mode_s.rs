//! T923: MODE's `S` and `SC` commands in `mode_session_with_files` with
//! OPER's solver, against recorded AVL sessions (`tests/data/modes`, see
//! its README): " Run case  N...", the trim from the run case's angles
//! and rates, `SYSMAT`'s and `APPMAT`'s systems as `SYSSHO` prints them,
//! the file prompt (blank answers, a new file that ends the loop, `n`
//! and `y` to the overwrite question, a folder that does not exist) and
//! `IRUNE` choosing the run cases. The terminal text and the files equal
//! AVL's apart from round-off numbers (below 1e-9 on both sides, or one
//! unit of the last digit off glibc).

mod common;

use std::path::PathBuf;

use volar_aero::operx::OperSolver;
use volar_dyn::modemenu::{
    EigFiles, EigFolder, EigSave, ModeContext, ModeSession, ModeStop, mode_session,
    mode_session_with_files,
};
use volar_io::case::RunFile;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn data() -> PathBuf {
    workspace_root().join("tests/data/modes")
}

/// A folder of files that keeps the names written, in order, with
/// whether the write worked.
#[derive(Debug)]
struct Recording {
    folder: EigFolder,
    writes: Vec<(String, bool)>,
}

impl EigFiles for Recording {
    fn exists(&self, name: &str) -> bool {
        self.folder.exists(name)
    }

    fn write(&mut self, name: &str, text: &str) -> std::io::Result<()> {
        let r = self.folder.write(name, text);
        self.writes.push((name.to_string(), r.is_ok()));
        r
    }
}

/// Replays `<keys>.keys` on sample `name` in an empty folder of its own;
/// returns the terminal text, the writes and the folder.
fn replay_keys(name: &str, keys: &str) -> (String, Vec<(String, bool)>, PathBuf) {
    let tag = keys;
    let keys = std::fs::read_to_string(data().join(format!("{keys}.keys"))).unwrap();
    let (case, mesh) = common::load_case(name);
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("{name} has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let title = case.avl.header.title.clone();
    let mut solver = OperSolver::new(case, mesh);
    let dir =
        std::env::temp_dir().join(format!("volar-mode-s-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = Recording {
        folder: EigFolder(dir.clone()),
        writes: Vec::new(),
    };
    let mut irun = 1;
    let mut s = ModeSession::default();
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("mode"));
    let (text, end) = {
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: name,
            solver: Some(&mut solver),
        };
        let save = EigSave {
            title: &title,
            files: &mut files,
        };
        mode_session_with_files(
            &mut s,
            &mut cx,
            lines.by_ref(),
            |_| unreachable!(),
            Some(save),
        )
    };
    assert_eq!(end, Ok(()), "{name}");
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"], "{name}");
    (text, files.writes, dir)
}

fn check(name: &str) -> (Vec<(String, bool)>, PathBuf) {
    check_keys(name, &format!("{name}-s"))
}

fn check_keys(name: &str, keys: &str) -> (Vec<(String, bool)>, PathBuf) {
    let (text, writes, dir) = replay_keys(name, keys);
    let log = std::fs::read_to_string(data().join(format!("{keys}.log")))
        .unwrap()
        .replace("\r\n", "\n");
    let noise = common::compare_replay(log.as_bytes(), text.as_bytes());
    eprintln!("{name}: {noise} round-off numbers differ");
    (writes, dir)
}

#[test]
fn plane_s_and_sc_with_files() {
    let (writes, dir) = check("plane");
    // SC's new file, then (after `n`, no write) SC's overwrite, then the
    // folder that does not exist ("* File OPEN error").
    assert_eq!(
        writes,
        [
            ("plane.sys".to_string(), true),
            ("plane.sys".to_string(), true),
            ("nodir/x.sys".to_string(), false)
        ]
    );
    let ours = std::fs::read(dir.join("plane.sys")).unwrap();
    let avl = std::fs::read(data().join("plane-s.sys")).unwrap();
    let noise = common::compare_file(&avl, &ours);
    eprintln!("plane.sys: {noise} round-off numbers differ");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn supra_all_cases_then_a_file_then_one_case() {
    let (writes, dir) = check("supra");
    // SC writes after case 2 and returns to the menu (cases 3 to 5 not
    // run), as the log's text shows.
    assert_eq!(writes, [("supra.sys".to_string(), true)]);
    let ours = std::fs::read(dir.join("supra.sys")).unwrap();
    let avl = std::fs::read(data().join("supra-s.sys")).unwrap();
    let noise = common::compare_file(&avl, &ours);
    eprintln!("supra.sys: {noise} round-off numbers differ");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_name_without_files_stops_the_replay() {
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!()
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let mut solver = OperSolver::new(case, mesh);
    let mut irun = 1;
    let mut cx = ModeContext {
        tables: &mut tables,
        irun: &mut irun,
        units: &units,
        fildef: "plane",
        solver: Some(&mut solver),
    };
    let (text, end) = mode_session(
        &mut ModeSession::default(),
        &mut cx,
        ["s", "x.sys"],
        |_| unreachable!(),
    );
    assert_eq!(end, Err(ModeStop::Unsupported("S   ".into())));
    assert!(text.ends_with("\n Enter output filename (or <Return>): "));
    // The input ends at the file name.
    let (_, end) = mode_session(
        &mut ModeSession::default(),
        &mut cx,
        ["sc"],
        |_| unreachable!(),
    );
    assert_eq!(end, Err(ModeStop::InputEnded));
}

/// T1195: `STRIP` drops a file name's leading and trailing blanks before
/// `OPEN` and `LOWRIT` (recorded `plane-sblank`: `S` with `  plane.sys`,
/// then `S` with `   plane.sys  ` answered `y`): one file, `plane.sys`.
#[test]
fn s_strips_the_file_name() {
    let (writes, dir) = check_keys("plane", "plane-sblank");
    assert_eq!(
        writes,
        [
            ("plane.sys".to_string(), true),
            ("plane.sys".to_string(), true)
        ]
    );
    let ours = std::fs::read(dir.join("plane.sys")).unwrap();
    let avl = std::fs::read(data().join("plane-sblank.sys")).unwrap();
    let noise = common::compare_file(&avl, &ours);
    eprintln!("plane.sys: {noise} round-off numbers differ");
    let _ = std::fs::remove_dir_all(dir);
}
