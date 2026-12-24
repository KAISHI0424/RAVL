//! T924: MODE's `W` command in `mode_session_with_files` with OPER's
//! solver, against recorded AVL sessions (`tests/data/modew`, see its
//! README): the file-name prompt, `LOWRIT`'s overwrite question (`n`,
//! `y`, a blank answer, `No`), a folder that does not exist, `W` before
//! `N`, and `IRUNE` choosing the run cases. The terminal text equals
//! AVL's outside the mode listings (round-off numbers aside, as T922
//! checks them); each file written equals AVL's in its header lines and
//! has the same eigenvalue lines, each to AVL's printed 8 digits, in
//! AVL's order (T1018: EISPACK RG's).

mod common;

use std::path::{Path, PathBuf};

use volar_aero::operx::OperSolver;
use volar_dyn::modemenu::{
    EigFiles, EigFolder, EigSave, ModeContext, ModeSession, ModeStop, mode_session_with_files,
};
use volar_io::case::RunFile;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn data() -> PathBuf {
    workspace_root().join("tests/data/modew")
}

/// The writes a [`Recording`] saw: name, then the text or the error.
type Writes = Vec<(String, std::io::Result<String>)>;

/// A folder of files that keeps every write's name and text, in order.
#[derive(Debug)]
struct Recording {
    folder: EigFolder,
    writes: Writes,
}

impl EigFiles for Recording {
    fn exists(&self, name: &str) -> bool {
        self.folder.exists(name)
    }

    fn write(&mut self, name: &str, text: &str) -> std::io::Result<()> {
        let r = self.folder.write(name, text);
        let kept = match &r {
            Ok(()) => Ok(text.to_string()),
            Err(e) => Err(std::io::Error::new(e.kind(), e.to_string())),
        };
        self.writes.push((name.to_string(), kept));
        r
    }
}

/// A fresh empty folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("volar-mode-w-{}-{tag}", volar_testdata::test_id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Replays `<keys>` (MODE first, `quit` last) on sample `name` in an
/// empty folder; returns the terminal text, the session's end, the
/// writes and the folder.
fn replay(
    name: &str,
    keys: &str,
    tag: &str,
) -> (String, Result<(), ModeStop>, Writes, PathBuf, ModeSession) {
    let keys = std::fs::read_to_string(data().join(keys)).unwrap();
    let (case, mesh) = common::load_case(name);
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("{name} has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let title = case.avl.header.title.clone();
    let mut solver = OperSolver::new(case, mesh);
    let dir = folder(tag);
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
        // D reads from the same folder W writes to.
        let here = dir.clone();
        mode_session_with_files(
            &mut s,
            &mut cx,
            lines.by_ref(),
            move |n| std::fs::read_to_string(here.join(n)),
            Some(save),
        )
    };
    if end.is_ok() {
        assert_eq!(lines.collect::<Vec<_>>(), ["quit"], "{name}");
    }
    (text, end, files.writes, dir, s)
}

/// The text with each `EIGLST` mode block (the eigenvalue line and four
/// vector lines) replaced by a marker.
fn mask_modes(text: &str) -> String {
    let mut masked = String::new();
    let mut left = 0;
    for l in text.split_inclusive('\n') {
        if l.starts_with("  mode") {
            masked.push_str("[mode]\n");
            left = 4;
        } else if left > 0 {
            left -= 1;
        } else {
            masked.push_str(l);
        }
    }
    masked
}

/// Half a unit of the last digit of a printed number.
fn half_unit(x: &str) -> f64 {
    0.5 * common::last_digit(x)
}

/// VOLAR's eigenvalue file against AVL's: the three header lines byte for
/// byte, then the same number of lines, each AVL line matched to one
/// VOLAR line of the same run case whose values are within AVL's printed
/// digits; every VOLAR line is matched once, and each VOLAR line keeps
/// AVL's layout (` I7, 2G18.8` with G's blanks). Returns the number of
/// eigenvalue lines.
fn check_file(what: &str, avl: &str, ours: &str) -> usize {
    let a: Vec<&str> = avl.lines().collect();
    let o: Vec<&str> = ours.lines().collect();
    assert_eq!(a[..3], o[..3], "{what}: header");
    assert_eq!(a.len(), o.len(), "{what}: lines");
    let parse = |l: &str| -> (usize, [(f64, String); 2]) {
        assert_eq!(l.len(), 44, "{what}: {l:?}");
        let run = l[..8].trim().parse().unwrap();
        let v = |s: &str| (s.trim().parse::<f64>().unwrap(), s.trim().to_string());
        (run, [v(&l[8..26]), v(&l[26..44])])
    };
    let ours: Vec<_> = o[3..].iter().map(|l| parse(l)).collect();
    let mut used = vec![false; ours.len()];
    for (i, l) in a[3..].iter().enumerate() {
        let (run, [(re, tre), (im, tim)]) = parse(l);
        let hit = (0..ours.len()).find(|&k| {
            let (r, [(ore, _), (oim, _)]) = &ours[k];
            !used[k]
                && *r == run
                && (ore - re).abs() <= 1.0001 * half_unit(&tre)
                && (oim - im).abs() <= 1.0001 * half_unit(&tim)
        });
        let k =
            hit.unwrap_or_else(|| panic!("{what}: no VOLAR line for {l:?} in\n{}", o.join("\n")));
        used[k] = true;
        // T1018: in AVL's order (EISPACK RG's), line for line.
        assert_eq!(k, i, "{what}: {l:?} is VOLAR's line {k}");
    }
    a.len() - 3
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap()
}

#[test]
fn w_writes_and_asks_as_avl_does() {
    let (text, end, writes, dir, _) = replay("plane", "plane-w.keys", "plane");
    assert_eq!(end, Ok(()));
    let log = read(&data(), "plane-w.log").replace("\r\n", "\n");
    let noise = common::compare_replay(mask_modes(&log).as_bytes(), mask_modes(&text).as_bytes());
    eprintln!("plane-w: {noise} round-off numbers differ");
    // Six writes: header only, the overwrite, other.eig, its overwrite,
    // and twice the folder that does not exist (nothing printed).
    let names: Vec<&str> = writes.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "plane.eig",
            "plane.eig",
            "other.eig",
            "other.eig",
            "nodir/x.eig",
            "nodir/x.eig"
        ]
    );
    let before = read(&data(), "plane-before-n.eig");
    assert_eq!(writes[0].1.as_ref().unwrap(), &before);
    assert!(writes[4].1.is_err() && writes[5].1.is_err());
    // What the folder holds at the end, against AVL's.
    assert_eq!(
        check_file(
            "plane.eig",
            &read(&data(), "plane-w.eig"),
            &read(&dir, "plane.eig")
        ),
        8
    );
    assert_eq!(
        check_file(
            "other.eig",
            &read(&data(), "other-w.eig"),
            &read(&dir, "other.eig")
        ),
        8
    );
    // The two other.eig writes saw the same modes.
    assert_eq!(writes[2].1.as_ref().unwrap(), writes[3].1.as_ref().unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn w_before_n_writes_the_header() {
    let (text, end, writes, dir, _) = replay("plane", "plane-before-n.keys", "before");
    assert_eq!(end, Ok(()));
    assert!(text.contains(" .MODE   c>   Enter eigenvalue save filename: plane.eig\n"));
    assert_eq!(writes.len(), 1);
    assert_eq!(read(&dir, "plane.eig"), read(&data(), "plane-before-n.eig"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn w_writes_the_chosen_run_cases() {
    let (text, end, writes, dir, _) = replay("supra", "supra-w.keys", "supra");
    assert_eq!(end, Ok(()));
    let log = read(&data(), "supra-w.log").replace("\r\n", "\n");
    let noise = common::compare_replay(mask_modes(&log).as_bytes(), mask_modes(&text).as_bytes());
    eprintln!("supra-w: {noise} round-off numbers differ");
    assert_eq!(writes.len(), 2);
    assert_eq!(
        check_file(
            "supra.eig",
            &read(&data(), "supra-w.eig"),
            &read(&dir, "supra.eig")
        ),
        40
    );
    assert_eq!(
        check_file(
            "supra2.eig",
            &read(&data(), "supra2-w.eig"),
            &read(&dir, "supra2.eig")
        ),
        8
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn w_stops_where_the_input_ends() {
    // The input ends at the name, then at the overwrite question.
    let dir = folder("ends");
    std::fs::write(dir.join("plane.eig"), "old").unwrap();
    for (keys, writes) in [("mode\nw\n", 0), ("mode\nw\n\n", 0)] {
        let (case, mesh) = common::load_case("plane");
        let RunFile::Read { mut tables, .. } = case.run.clone() else {
            panic!()
        };
        let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
        let mut solver = OperSolver::new(case, mesh);
        let mut files = Recording {
            folder: EigFolder(dir.clone()),
            writes: Vec::new(),
        };
        let mut irun = 1;
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: "plane",
            solver: Some(&mut solver),
        };
        let save = EigSave {
            title: "t",
            files: &mut files,
        };
        let (text, end) = mode_session_with_files(
            &mut ModeSession::default(),
            &mut cx,
            keys.lines().skip(1),
            |_| unreachable!(),
            Some(save),
        );
        assert_eq!(end, Err(ModeStop::InputEnded), "{keys:?}");
        assert_eq!(files.writes.len(), writes);
        assert_eq!(
            text.ends_with(" File  plane.eig  exists.  Overwrite?  Y\n"),
            keys.ends_with("\n\n"),
            "{text}"
        );
    }
    assert_eq!(read(&dir, "plane.eig"), "old");
    let _ = std::fs::remove_dir_all(dir);
}

/// T1183: `N` skips a run case OPER made ill-posed and keeps its old
/// eigenvalues (AVL's `NEIGEN`/`EVAL` of the first `N`), so `W` writes
/// them: supra `N` on all cases, OPER drives case 2's beta by CL, `N`
/// again (case 2 skipped), `W`. The file equals AVL's as `check_file`
/// compares them, and case 2's lines are the first `N`'s eigenvalues.
#[test]
fn w_after_a_skipped_case_keeps_its_old_eigenvalues() {
    use volar_aero::oper::{OperContext, oper_session};
    let keys = std::fs::read_to_string(data().join("supra-skip-w.keys")).unwrap();
    let (case, mesh) = common::load_case("supra");
    let RunFile::Read { mut tables, .. } = case.run.clone() else {
        panic!("supra has a .run file");
    };
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let title = case.avl.header.title.clone();
    let file = case.avl.clone();
    let mut solver = OperSolver::new(case, mesh);
    let dir = folder("skip");
    let mut files = Recording {
        folder: EigFolder(dir.clone()),
        writes: Vec::new(),
    };
    let mut irun = 1;
    let mut s = ModeSession::default();
    let mut lines = keys.lines();
    let mut texts = Vec::new();
    let mut first = Vec::new();
    while let Some(menu) = lines.next() {
        match menu {
            "mode" => {
                let mut cx = ModeContext {
                    tables: &mut tables,
                    irun: &mut irun,
                    units: &units,
                    fildef: "supra",
                    solver: Some(&mut solver),
                };
                let save = EigSave {
                    title: &title,
                    files: &mut files,
                };
                let (text, end) = mode_session_with_files(
                    &mut s,
                    &mut cx,
                    lines.by_ref(),
                    |_| unreachable!(),
                    Some(save),
                );
                assert_eq!(end, Ok(()));
                if first.is_empty() {
                    first = s.modes.clone();
                }
                texts.push(text);
            }
            "oper" => {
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
                    solver: None,
                };
                let (_, end) = oper_session(&mut cx, lines.by_ref());
                assert_eq!(end, Ok(()));
            }
            "quit" => break,
            other => panic!("{other}"),
        }
    }
    assert_eq!(texts.len(), 2);
    assert!(texts[1].contains("\n ** Skipping ill-posed run case           2\n"));
    // Case 2 kept the first N's modes; the others were computed again.
    assert_eq!(s.modes[1], first[1]);
    assert_eq!(s.modes.iter().filter(|m| m.len() == 8).count(), 5);
    assert_eq!(files.writes.len(), 1);
    let ours = read(&dir, "supra.eig");
    assert_eq!(
        check_file("supra.eig", &read(&data(), "supra-skip-w.eig"), &ours),
        40
    );
    let case2: Vec<&str> = ours
        .lines()
        .filter(|l| l.starts_with("       2 "))
        .collect();
    assert_eq!(case2.len(), 8);
    let _ = std::fs::remove_dir_all(dir);
}

/// T1192: `W` then `D` with the same name: the overlay reads VOLAR's own
/// file back to the eigenvalues `N` left, to the 8 printed digits, and
/// the terminal text equals AVL's (recorded `plane-wd`).
#[test]
fn d_reads_back_the_file_w_wrote() {
    let (text, end, writes, dir, s) = replay("plane", "plane-wd.keys", "wd");
    assert_eq!(end, Ok(()));
    let log = read(&data(), "plane-wd.log").replace("\r\n", "\n");
    let noise = common::compare_replay(mask_modes(&log).as_bytes(), mask_modes(&text).as_bytes());
    eprintln!("plane-wd: {noise} round-off numbers differ");
    assert!(text.contains("\n Overlay plotting enabled\n"));
    assert_eq!(writes.len(), 1);
    assert!(s.overlay.on);
    let data = s.overlay.data.as_ref().expect("D read the file");
    assert!(!data.read_error);
    assert_eq!(data.runs[0].len(), 8);
    assert!(data.runs[1..].iter().all(Vec::is_empty));
    // Each value read back is N's eigenvalue to G18.8's 8 digits.
    for (e, m) in data.runs[0].iter().zip(&s.modes[0]) {
        for (r, v) in [(e.re, m.value.re), (e.im, m.value.im)] {
            let half = 5e-9 * 10f64.powi(v.abs().log10().ceil() as i32);
            assert!(
                (r - v).abs() <= half.max(5e-8 * f64::MIN_POSITIVE),
                "{r} vs {v}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// T1193: `C` replaces `N`'s modes of the run case, so `W` writes
/// APPMAT's eigenvalues (recorded `plane-cw`: `N`, `C`, `W`): the file
/// equals AVL's as `check_file` compares them, and differs from what `W`
/// wrote after `N` alone (`plane-w.eig`).
#[test]
fn w_after_c_writes_the_approximate_eigenvalues() {
    let (text, end, writes, dir, _) = replay("plane", "plane-cw.keys", "cw");
    assert_eq!(end, Ok(()));
    let log = read(&data(), "plane-cw.log").replace("\r\n", "\n");
    let noise = common::compare_replay(mask_modes(&log).as_bytes(), mask_modes(&text).as_bytes());
    eprintln!("plane-cw: {noise} round-off numbers differ");
    assert_eq!(writes.len(), 1);
    let ours = read(&dir, "plane.eig");
    assert_eq!(
        check_file("plane.eig", &read(&data(), "plane-cw.eig"), &ours),
        8
    );
    // N's file and C's file share no eigenvalue line.
    let n = read(&data(), "plane-w.eig");
    let n_lines: Vec<&str> = n.lines().skip(3).collect();
    assert!(ours.lines().skip(3).all(|l| !n_lines.contains(&l)));
    let _ = std::fs::remove_dir_all(dir);
}

/// T1194: a name with an inner blank (recorded `plane-wblank`: `N`, `W my
/// file.eig`, `W` again with `y`): AVL opens the whole name, `LOWRIT`
/// shows it up to its first blank ("File  my  exists."). The text equals
/// AVL's and the file `my file.eig` equals AVL's as `check_file` compares.
#[test]
fn w_to_a_name_with_a_blank() {
    let (text, end, writes, dir, _) = replay("plane", "plane-wblank.keys", "wblank");
    assert_eq!(end, Ok(()));
    let log = read(&data(), "plane-wblank.log").replace("\r\n", "\n");
    let noise = common::compare_replay(mask_modes(&log).as_bytes(), mask_modes(&text).as_bytes());
    eprintln!("plane-wblank: {noise} round-off numbers differ");
    assert!(text.contains("\n File  my  exists.  Overwrite?  Y\n"));
    let names: Vec<&str> = writes.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(names, ["my file.eig", "my file.eig"]);
    assert_eq!(
        check_file(
            "my file.eig",
            &read(&data(), "plane-wblank.eig"),
            &read(&dir, "my file.eig")
        ),
        8
    );
    let _ = std::fs::remove_dir_all(dir);
}
