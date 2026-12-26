//! T266: AVL keeps stale control data after a second `LOAD` in one
//! session (tests/data/secondload, see its README). MAKESURF and SDUPL set
//! the control data (`DCONTROL`, `VHINGE`) only for the controls declared
//! so far, so b.avl's wing, built before b's control `elevator` is
//! declared on the stab, keeps a.avl's `flap` data in control slot 1
//! after `LOAD a.avl`, `LOAD b.avl`: deflecting the elevator then also
//! deflects the wing as a's flap. VOLAR builds every file fresh, so its
//! result is AVL's `LOAD b.avl` alone: the replayed OPER session equals
//! that log apart from round-off numbers, and its FT numbers are AVL's
//! printed digits, while the two-load session's are not. (`volar replay`
//! with a `LOAD` in its keystrokes keeps the flap, as AVL does: T2786,
//! crates/volar-cli/tests/replay_load.rs.)

mod common;

use volar_aero::oper::{OperContext, oper_session};
use volar_aero::operx::OperSolver;
use volar_geom::mesh::Mesh;
use volar_io::case::{RunFile, load};
use volar_io::run::tables::UnitNames;
use volar_testdata::workspace_root;

/// The value printed after `name =` in the last FT listing of `text`.
fn last_ft(text: &str, name: &str) -> String {
    let head = " Vortex Lattice Output -- Total Forces";
    let ft = &text[text.rfind(head).unwrap_or_else(|| panic!("no FT"))..];
    let at = ft
        .find(&format!("{name} ="))
        .unwrap_or_else(|| panic!("{name}"));
    ft[at + name.len() + 2..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_string()
}

/// The log from its `n`-th `AVL   c>` prompt (from 0) on.
fn from_prompt(log: &[u8], n: usize) -> &[u8] {
    let mark = b" AVL   c>  ";
    let at = log
        .windows(mark.len())
        .enumerate()
        .filter(|(_, w)| *w == mark)
        .nth(n)
        .unwrap()
        .0;
    &log[at..]
}

#[test]
fn volar_builds_b_fresh_as_avl_does_with_b_alone() {
    let dir = workspace_root().join("tests/data/secondload");
    let path = dir.join("b.avl");
    let case = load(&path).unwrap();
    assert!(matches!(case.run, RunFile::Missing));
    let mesh = Mesh::from_avl(&case.avl, &dir, false).unwrap();
    // The wing (and its image) carries no elevator data; the stab does.
    let on_wing = mesh.vortices[..mesh.surface_vortices(1).end]
        .iter()
        .filter(|v| v.control_gain[0] != 0.0)
        .count();
    assert_eq!(on_wing, 0);
    assert!(mesh.vortices.iter().any(|v| v.control_gain[0] != 0.0));

    let keys = std::fs::read_to_string(dir.join("b-alone.keys")).unwrap();
    let mut lines = keys.lines();
    assert_eq!(lines.next(), Some("load b.avl"));
    assert_eq!(lines.next(), Some("oper"));
    let units = UnitNames::default();
    let (mut irun, mut irune) = (1, 0);
    let (mut solver, mut tables) = OperSolver::for_case(case.clone(), mesh);
    let (text, end) = {
        let mut cx = OperContext {
            file: &case.avl,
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
        oper_session(&mut cx, lines.by_ref())
    };
    assert_eq!(end, Ok(()));
    assert_eq!(lines.collect::<Vec<_>>(), ["quit"]);
    let alone = std::fs::read(dir.join("b-alone.log")).unwrap();
    let noise = common::compare_replay(from_prompt(&alone, 1), &text);
    eprintln!("{noise} round-off numbers differ");

    let text = String::from_utf8(text).unwrap();
    let alone = String::from_utf8_lossy(&alone).replace("\r\n", "\n");
    let stale = String::from_utf8_lossy(&std::fs::read(dir.join("a-then-b.log")).unwrap())
        .replace("\r\n", "\n");
    // docs/avl-session-state.md quotes these numbers in its table.
    let names = ["CLtot", "CDind", "Cmtot", "CXtot", "e"];
    let want_alone = ["0.43932", "0.0108143", "-0.62800", "0.01219", "0.5118"];
    let want_stale = ["0.88904", "0.0248241", "-0.47456", "0.02174", "0.8767"];
    for ((name, a), s) in names.iter().zip(want_alone).zip(want_stale) {
        assert_eq!(last_ft(&alone, name), a, "{name}");
        assert_eq!(last_ft(&stale, name), s, "{name}");
        assert_eq!(last_ft(&text, name), a, "VOLAR {name}");
    }
    let page = volar_testdata::doc_text("docs/avl-session-state.md");
    for (label, row) in [
        ("`LOAD b.avl` alone", want_alone),
        ("`LOAD a.avl`, then `LOAD b.avl`", want_stale),
        ("VOLAR with `b.avl`", want_alone),
    ] {
        let line = format!("| {label} | {} |", row.join(" | "));
        assert!(
            page.contains(&line),
            "docs/avl-session-state.md: no `{line}`"
        );
    }
}
