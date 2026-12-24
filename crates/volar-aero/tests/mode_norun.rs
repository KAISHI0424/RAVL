//! T1147: MODE's `N` for a case without a `.run` file. plane copied
//! without plane.run: OPER's sessions start from `startup_tables`
//! (RUNINI's one case with the mass file's values); `M` sets V 20, then
//! MODE `N` through OPER's solver. The text equals the recorded AVL
//! session (tests/data/modenorun) outside the mode lines apart from
//! round-off numbers, and each of AVL's eigenvalues equals one of
//! VOLAR's to its printed digits (every VOLAR mode matched once).

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_aero::{case_parameters, startup_tables};
use volar_dyn::eigen::Mode;
use volar_dyn::modemenu::{ModeContext, ModeSession, ModeSolver, mode_session};
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::run::read::RunTables;
use volar_io::run::tables::{UNNAMED, UnitNames};
use volar_testdata::{sample_path, workspace_root};

/// OPER's solver, keeping the modes of every `N`.
#[derive(Debug)]
struct Recorder {
    inner: OperSolver,
    modes: Vec<Vec<Mode>>,
}

impl ModeSolver for Recorder {
    fn n_variables(&self) -> usize {
        self.inner.n_variables()
    }

    fn eigenmodes(
        &mut self,
        tables: &mut RunTables,
        ir: usize,
        approximate: bool,
        out: &mut String,
    ) -> Result<Vec<Mode>, String> {
        let m = self.inner.eigenmodes(tables, ir, approximate, out)?;
        self.modes.push(m.clone());
        Ok(m)
    }
}

/// The text with each mode's eigenvalue line and four vector lines
/// replaced by markers, and the eigenvalue lines.
fn split_modes(text: &str) -> (String, Vec<String>) {
    let mut masked = String::new();
    let mut modes = Vec::new();
    let mut left = 0;
    for l in text.split_inclusive('\n') {
        if l.starts_with("  mode") {
            modes.push(l.trim_end().to_string());
            masked.push_str("[mode]\n");
            left = 4;
        } else if left > 0 {
            masked.push_str("[vector]\n");
            left -= 1;
        } else {
            masked.push_str(l);
        }
    }
    (masked, modes)
}

fn plane_without_run(tag: &str) -> (volar_io::case::Case, Mesh) {
    let d = std::env::temp_dir().join(format!(
        "volar-mode-norun-{}-{tag}",
        volar_testdata::test_id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    for ext in ["avl", "mass"] {
        std::fs::copy(
            sample_path(&format!("plane.{ext}")),
            d.join(format!("plane.{ext}")),
        )
        .unwrap();
    }
    let path = d.join("plane.avl");
    let case = load(&path).unwrap();
    assert!(matches!(case.run, RunFile::Missing));
    let latin1 = volar_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
    let mesh = Mesh::from_avl(&case.avl, &d, latin1).unwrap();
    (case, mesh)
}

#[test]
fn startup_tables_hold_runini_with_the_mass_file() {
    let (case, mesh) = plane_without_run("t1");
    let t = startup_tables(&case, mesh.n_controls);
    assert_eq!(t.nrun, 1);
    assert_eq!(t.titles[0].as_deref(), Some(UNNAMED));
    assert_eq!(t.parval[0], case_parameters(&case, 0).unwrap());
    assert_eq!(t.conval[0], vec![0.0; t.conval[0].len()]);
    // Every variable on its own constraint, as without the mass file.
    let plain = common::runini_tables(&case.avl, mesh.n_controls);
    assert_eq!(t.icon[0], plain.icon[0]);
    assert_ne!(t.parval[0], plain.parval[0]);
    // A case with a .run file: its tables.
    let (case, mesh) = common::load_case("plane");
    let RunFile::Read { tables, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    assert_eq!(&startup_tables(&case, mesh.n_controls), tables);
}

#[test]
fn mode_n_without_a_run_file_is_avls() {
    let dir = workspace_root().join("tests/data/modenorun");
    let keys = std::fs::read_to_string(dir.join("plane-norun-n.keys")).unwrap();
    let (case, mesh) = plane_without_run("t2");
    let mut tables = startup_tables(&case, mesh.n_controls);
    let units = UnitNames::from_mass(case.mass.as_ref().unwrap());
    let file = case.avl.clone();
    let mut solver = Recorder {
        inner: OperSolver::new(case, mesh),
        modes: Vec::new(),
    };
    let mut irun = 1;
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let oper_text = {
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
        let (text, end) = oper_session(&mut cx, lines.by_ref());
        assert_eq!(end, Ok(()));
        String::from_utf8(text).unwrap()
    };
    assert_eq!(tables.parval[0][volar_dyn::sysmat::ip::VEE], 20.0);
    assert_eq!(lines.next(), Some("mode"));
    let mut s = ModeSession::default();
    let (text, end) = {
        let mut cx = ModeContext {
            tables: &mut tables,
            irun: &mut irun,
            units: &units,
            fildef: "plane",
            solver: Some(&mut solver),
        };
        mode_session(&mut s, &mut cx, lines.by_ref(), |_| unreachable!())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);

    let log = std::fs::read_to_string(dir.join("plane-norun-n.log"))
        .unwrap()
        .replace("\r\n", "\n");
    // OPER's text from its first menu, MODE's from its first menu.
    let oper_at = log.find(" Operation of run case").unwrap();
    let mode_at = log.find("  Run-case parameters for eigenmode").unwrap();
    let oper_ours = &oper_text[oper_text.find(" Operation of run case").unwrap()..];
    let avl_oper = &log[oper_at..oper_at + oper_ours.len()];
    assert_eq!(oper_ours, avl_oper);
    // MODE's text from the top-level prompt before it, as mode_nc.rs
    // compares it.
    let top = log[..mode_at].rfind(" AVL   c>  ").unwrap();
    let (avl_masked, avl_modes) = split_modes(&log[top..]);
    let (our_masked, _) = split_modes(&text);
    let noise = common::compare_replay(avl_masked.as_bytes(), our_masked.as_bytes());
    eprintln!("{noise} round-off numbers differ");
    let modes = &solver.modes;
    assert_eq!(modes.len(), 1);
    assert_eq!(modes[0].len(), 8);
    assert_eq!(avl_modes.len(), 8);
    let mut matched = Vec::new();
    for line in &avl_modes {
        let n: Vec<(f64, &str)> = line[9..]
            .split_whitespace()
            .filter_map(|t| t.parse::<f64>().ok().map(|v| (v, t)))
            .collect();
        assert_eq!(n.len(), 2, "{line}");
        let half = |t: &str| 0.5 * common::last_digit(t) * 1.0001;
        let k = (0..8)
            .find(|&k| {
                let v = modes[0][k].value;
                (v.re - n[0].0).abs() <= half(n[0].1) && (v.im - n[1].0).abs() <= half(n[1].1)
            })
            .unwrap_or_else(|| panic!("{line}: {:?}", modes[0]));
        matched.push(k);
    }
    matched.sort_unstable();
    assert_eq!(matched, (0..8).collect::<Vec<_>>());
}
