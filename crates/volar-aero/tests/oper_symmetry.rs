//! T969: `OUTTOT`'s symmetry lines in `oper_session`
//! (`tests/data/opersym`, see its README): testdes (Y wall plane) with
//! `X`, `FT` to the screen, `FT` to a file and `W` (the lines alone on
//! the screen, none in the files). AVL's text and files apart from
//! round-off numbers. The Z forms are checked by hand.

mod common;

use std::path::PathBuf;

use volar_aero::oper::{OperContext, RunFiles, oper_session};
use volar_aero::operx::{OperSolver, symmetry_lines, with_symmetry};
use volar_aero::options::OperOptions;
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(workspace_root().join("tests/data/opersym").join(name)).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "volar-oper-sym-{tag}-{}",
        volar_testdata::test_id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn testdes_symmetry_lines() {
    let keys = String::from_utf8(data("testdes-sym.keys")).unwrap();
    let (case, mesh) = common::load_case("testdes");
    let mut tables = common::runini_tables(&case.avl, mesh.n_controls);
    let units = UnitNames::default();
    let mut options = OperOptions::new(&case.avl);
    let dir = scratch("testdes");
    let mut files = RunFiles {
        dir: dir.clone(),
        default_name: "testdes.run".into(),
    };
    let (mut irun, mut irune) = (1, 0);
    let mut solver = OperSolver::new(case.clone(), mesh);
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("oper"));
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
            tables: &mut tables,
            irun: &mut irun,
            irune: &mut irune,
            units: &units,
            latin1: false,
            files: Some(&mut files),
            mass: None,
            options: Some(&mut options),
            references: None,
            solver: Some(&mut solver),
        };
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let noise = common::compare_replay(&data("testdes-sym.log"), &text);
    let file = std::fs::read(dir.join("f.txt")).unwrap();
    let n = common::compare_file(&data("ft.txt"), &file);
    let w = std::fs::read(dir.join("w.txt")).unwrap();
    let nw = common::compare_file(&data("w.txt"), &w);
    eprintln!("{noise} + {n} + {nw} round-off numbers differ");
    assert!(!String::from_utf8(w).unwrap().contains("Symmetry"));
    let text = String::from_utf8(text).unwrap();
    let y = " Y Symmetry: Wall plane   at Ysym =    0.0000\n";
    assert_eq!(text.matches(y).count(), 4);
    assert_eq!(text.matches(&format!("c>  {y}")).count(), 1);
    assert_eq!(
        text.matches(&format!("     # Vortices = 128\n{y}")).count(),
        2
    );
    assert!(!String::from_utf8(file).unwrap().contains("Symmetry"));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every sign of the two symmetry flags, and no lines without symmetry
/// (where the FT text stays as it is).
#[test]
fn symmetry_line_forms() {
    let (case, _) = common::load_case("testdes");
    let mut file = case.avl.clone();
    let mut o = OperOptions::new(&file);
    let mut lines = |iy: i32, iz: i32, z: f64| {
        file.header.iysym = iy;
        o.izsym = iz;
        o.zsym = z;
        symmetry_lines(&file, Some(&o))
    };
    assert_eq!(lines(0, 0, 1.0), "");
    assert_eq!(
        lines(1, 0, 1.0),
        " Y Symmetry: Wall plane   at Ysym =    0.0000\n"
    );
    assert_eq!(
        lines(-1, 0, 1.0),
        " Y Symmetry: Free surface at Ysym =    0.0000\n"
    );
    assert_eq!(
        lines(0, 1, 1.25),
        " Z Symmetry: Ground plane at Zsym =    1.2500\n"
    );
    assert_eq!(
        lines(-1, -1, -0.5),
        " Y Symmetry: Free surface at Ysym =    0.0000\n Z Symmetry: Free surface at Zsym =   -0.5000\n"
    );
    let ft = " ---\n Vortex Lattice Output -- Total Forces\n     # Vortices = 128\n\n  Sref\n";
    assert_eq!(with_symmetry(ft, ""), ft);
    assert_eq!(
        with_symmetry(ft, "S\n"),
        " ---\n Vortex Lattice Output -- Total Forces\n     # Vortices = 128\nS\n\n  Sref\n"
    );
}
