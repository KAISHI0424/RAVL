//! T923: MODE's `S` and `SC` commands in `mode_session_with_files` with
//! OPER's solver, against recorded AVL sessions (`tests/data/modes`, see
//! its README): " Run case  N...", the trim from the run case's angles
//! and rates, `SYSMAT`'s and `APPMAT`'s systems as `SYSSHO` prints them,
//! the file prompt (blank answers, a new file that ends the loop, `n`
//! and `y` to the overwrite question, a folder that does not exist) and
//! `IRUNE` choosing the run cases. The terminal text and the files equal
//! AVL's apart from round-off numbers (below 1e-9 on both sides, or one
//! unit of the last digit off glibc).
//! T1184: `S` and `SC` on a run case whose trim fails ("Trim convergence
//! failed"): the system at the state `EXEC` left. T1196: bd2's seven run
//! cases (a body, the CG moving aft), whose trims keep the first case's body
//! setup as AVL's do.

mod common;

use std::path::PathBuf;

use volar_aero::oper::{OperContext, oper_session};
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
    let mut lines = keys.lines().peekable();
    if lines.next_if_eq(&"oper").is_some() {
        // T1184: OPER first, its text against the log up to MODE's prompt.
        let file = solver.case.avl.clone();
        let mut irune = 0;
        let mut cx = OperContext {
            file: &file,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: None,
            mass: None,
            options: None,
            references: None,
            solver: Some(&mut solver),
        };
        let (text, end) = oper_session(&mut cx, lines.by_ref());
        assert_eq!(end, Ok(()), "{name}");
        assert_eq!(common::compare_replay(log(tag).as_bytes(), &text), 0);
    }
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

/// `<keys>.log`, AVL's terminal text.
fn log(keys: &str) -> String {
    std::fs::read_to_string(data().join(format!("{keys}.log")))
        .unwrap()
        .replace("\r\n", "\n")
}

fn check(name: &str) -> (Vec<(String, bool)>, PathBuf) {
    check_keys(name, &format!("{name}-s"))
}

fn check_keys(name: &str, keys: &str) -> (Vec<(String, bool)>, PathBuf) {
    let (text, writes, dir) = replay_keys(name, keys);
    let mut log = log(keys);
    if keys.ends_with("-sfail") {
        // From MODE's prompt, after OPER's.
        let (at, _) = log.match_indices(" AVL   c>  ").nth(1).unwrap();
        log.replace_range(..at, "");
    }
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

/// T1184: plane with its controls fixed and alpha trimmed to a Cm it can't
/// reach: `S` and `SC` print the ten steps, "Trim convergence failed" and
/// then the system at the state the last step left, and write it.
#[test]
fn a_failed_trim_prints_the_state_it_left() {
    let (writes, dir) = check_keys("plane", "plane-sfail");
    assert_eq!(
        writes,
        ["fail.sys", "fail2.sys"].map(|f| (f.to_string(), true))
    );
    let log = log("plane-sfail");
    assert_eq!(
        log.matches(" Trim convergence failed\n\n      u ").count(),
        2
    );
    for (ours, avl) in [
        ("fail.sys", "plane-sfail-s.sys"),
        ("fail2.sys", "plane-sfail-sc.sys"),
    ] {
        let ours = std::fs::read(dir.join(ours)).unwrap();
        let avl = std::fs::read(data().join(avl)).unwrap();
        let noise = common::compare_file(&avl, &ours);
        eprintln!("{noise} round-off numbers differ");
    }
    // Not the system of the case that trims (plane-s.sys is its `SC`).
    let failed = std::fs::read_to_string(dir.join("fail2.sys")).unwrap();
    let trimmed = std::fs::read_to_string(data().join("plane-s.sys")).unwrap();
    assert_ne!(failed, trimmed);
    let _ = std::fs::remove_dir_all(dir);
}

/// T1196: bd2's cases 2 to 7 carry case 1's body setup.
#[test]
fn bd2_all_cases_carry_the_body_setup() {
    let (writes, dir) = check_keys("bd2", "bd2-s");
    assert_eq!(writes, []);
    let log = log("bd2-s");
    assert_eq!(log.matches("\n      u         w ").count(), 14);
    let _ = std::fs::remove_dir_all(dir);
    // The first `S` block of case `k` in a text.
    let block = |text: &str, k: usize| -> volar_dyn::listing::SysText {
        let at = text.find(&format!(" Run case  {k}...\n")).unwrap();
        let u = at + text[at..].find("\n      u         w ").unwrap();
        volar_dyn::listing::read_sys_text(&text[u..]).unwrap()
    };
    // A session that starts at the case has its own setup: another system,
    // seen in the printed digits.
    let mut other = Vec::new();
    for k in 2..=7 {
        let (case, mesh) = common::load_case("bd2");
        let RunFile::Read { mut tables, .. } = case.run.clone() else {
            panic!()
        };
        let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
        let mut solver = OperSolver::new(case, mesh);
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut 1,
            units: &units,
            fildef: "bd2",
            solver: Some(&mut solver),
        };
        let k_text = k.to_string();
        let keys = [k_text.as_str(), "s", "", ""];
        let mut s = ModeSession::default();
        let (text, end) = mode_session(&mut s, &mut cx, keys, |_| unreachable!());
        assert_eq!(end, Ok(()));
        let (avl, fresh) = (block(&log, k), block(&text, k));
        assert_eq!(avl.controls, fresh.controls);
        let worst = (avl.a.iter().flatten())
            .zip(fresh.a.iter().flatten())
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max);
        if worst > 5e-4 {
            other.push(k);
        }
        eprintln!("case {k}: a differs by up to {worst:.1e}");
    }
    assert_eq!(other, [2, 3, 4, 5, 6, 7]);
}
