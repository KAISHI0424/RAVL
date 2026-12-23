//! T920: MODE's menu text (`tests/data/modemenu`, see its README): the
//! entry line, the run-case table and command list before every command,
//! the prompt, and "* Option not recognized" for unknown commands, equal
//! to recorded AVL 3.52 sessions byte for byte from MODE's entry to the
//! prompt that got the blank line.

use volar_dyn::modemenu::{MODE_PROMPT, OPTION_NOT_RECOGNIZED, mode_entry_line, mode_menu};
use volar_io::case::{RunFile, load};
use volar_io::run::read::RunTables;
use volar_io::run::tables::UnitNames;
use volar_testdata::{runs_dir, workspace_root};

fn sample(name: &str) -> (RunTables, UnitNames) {
    let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
    let RunFile::Read { tables, .. } = case.run else {
        panic!("{name} has a .run file");
    };
    let units = case
        .mass
        .as_ref()
        .map_or_else(UnitNames::default, UnitNames::from_mass);
    (tables, units)
}

/// Replays the commands after `mode` up to the blank line: `?` prints the
/// menu again, every other command here is unknown.
fn replay(name: &str) -> (String, usize) {
    let dir = workspace_root().join("tests/data/modemenu");
    let keys = std::fs::read_to_string(dir.join(format!("{name}-menu.keys"))).unwrap();
    let log = std::fs::read_to_string(dir.join(format!("{name}-menu.log"))).unwrap();
    let (tables, units) = sample(name);
    let parval = &tables.parval[..tables.nrun];
    let lines: Vec<&str> = keys.lines().collect();
    assert_eq!(lines[0], "mode");
    let mut text = mode_entry_line(&units);
    let mut unknown = 0;
    for line in &lines[1..] {
        text.push_str(&mode_menu(parval, &units, 0, false));
        text.push_str(MODE_PROMPT);
        if line.is_empty() {
            break;
        }
        if *line != "?" {
            text.push_str(OPTION_NOT_RECOGNIZED);
            unknown += 1;
        }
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
            "{name}: differs at byte {k}:\nAVL:  {:?}\nVOLAR: {:?}",
            &got[k.saturating_sub(200)..(k + 80).min(got.len())],
            &text[k.saturating_sub(200)..(k + 80).min(text.len())]
        );
    }
    // The blank line leaves MODE: AVL's own prompt follows.
    assert!(
        log[start + text.len()..].starts_with("\n AVL   c>  "),
        "{name}"
    );
    (text, unknown)
}

#[test]
fn supra_menu_session() {
    let (text, unknown) = replay("supra");
    assert_eq!(unknown, 3);
    assert_eq!(text.matches("Run-case parameters for eigenmode").count(), 5);
    assert!(text.starts_with("           3 Ixx         kg-m^2"));
}

#[test]
fn plane_menu_session() {
    let (text, unknown) = replay("plane");
    assert_eq!(unknown, 1);
    assert!(text.starts_with("           3 Ixx         slug-ft^2"));
}

#[test]
fn movie_toggle_and_selection_marks() {
    let (tables, units) = sample("supra");
    let parval = &tables.parval[..tables.nrun];
    let off = mode_menu(parval, &units, 0, false);
    let on = mode_menu(parval, &units, 0, true);
    assert!(off.contains("movie toggle  F\n") && on.contains("movie toggle  T\n"));
    assert_eq!(off.replace("toggle  F", "toggle  T"), on);
    // Case 2 alone carries the mark.
    let two = mode_menu(parval, &units, 2, false);
    let marked: Vec<&str> = two.lines().filter(|l| l.starts_with(" > ")).collect();
    assert_eq!(marked.len(), 1);
    assert!(marked[0].starts_with(" >  2 "));
    assert_eq!(off.lines().filter(|l| l.starts_with(" > ")).count(), 5);
    // The entry line is padded to AVL's 10 + 32 characters.
    let line = mode_entry_line(&units);
    assert_eq!(line.len(), 12 + 1 + 10 + 2 + 32 + 1);
}
