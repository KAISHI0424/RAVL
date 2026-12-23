//! T333: AVL's refusal of a run case whose variables share a constraint.
//! AVL refuses nothing else when constraints are set: CONSET accepts any
//! constraint for any variable (a control driven by a moment or by CL is
//! normal), and the one other message, EXEC's "Illegal constraint index",
//! cannot be reached because the menus and RUNGET only store indices of
//! existing constraints. The refusal is checked against a recorded AVL
//! session (`tests/data/conset/plane-shared.log`, how it was made is in
//! the README next to it) byte for byte, and the check itself against
//! CONLST's `**` marks on every reference run case and on random ones.

use proptest::prelude::*;
use volar_geom::input::{constraint_table, shared_constraint_message, shared_constraints};
use volar_io::case::{RunFile, load};
use volar_testdata::{outputs_dir, runs_dir, workspace_root};

/// (samples, run cases checked) over the reference logs, as in T332.
const COUNTS: (usize, usize) = (55, 89);

/// A recorded log as AVL wrote it: a Windows checkout turns its line ends
/// into CR LF, which AVL never printed.
fn lf(bytes: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, &b) in bytes.iter().enumerate() {
        if !(b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
            out.push(b);
        }
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Vec<usize> {
    (0..=hay.len().saturating_sub(needle.len()))
        .filter(|&i| hay[i..].starts_with(needle))
        .collect()
}

#[test]
fn xx_refuses_a_shared_constraint_as_avl_prints_it() {
    let log =
        lf(std::fs::read(workspace_root().join("tests/data/conset/plane-shared.log")).unwrap());
    let case = load(&runs_dir().join("plane.avl")).unwrap();
    let RunFile::Read { tables: t, .. } = &case.run else {
        panic!("plane has a .run file");
    };
    // The run case as read shares nothing.
    let mut icon = t.icon[0].clone();
    assert_eq!(icon.len(), 8, "5 flight variables, 3 controls");
    assert!(shared_constraints(&icon).is_empty());
    assert_eq!(icon[0], 6, "plane's alpha is driven by CL");
    // `b c 0.5`: beta -> CL = 0.5, so alpha and beta share CL.
    icon[1] = 6;
    let mut conval = t.conval[0].clone();
    conval[5] = 0.5;
    assert_eq!(shared_constraints(&icon), vec![1, 2]);
    let table = constraint_table(&case.avl, &icon, &conval).unwrap();
    let at = find(&log, &table);
    assert_eq!(
        at.len(),
        2,
        "CONLST printed the shared table after b and after XX"
    );

    // XX: the prompt, then the three lines, once; the case is skipped, so
    // the menu comes back without a solution.
    let msg = shared_constraint_message(1);
    assert_eq!(
        msg,
        " ** Run case           1  ...\n ** Flow solution is not possible.\n \
         ** Cannot impose a constraint more than once.\n"
    );
    let mut prompted = b"\n .OPER (case 1/1)   c>  ".to_vec();
    prompted.extend_from_slice(msg.as_bytes());
    prompted.extend_from_slice(b"\n Operation of run case 1/1:");
    let xx = find(&log, &prompted);
    assert_eq!(xx.len(), 1, "XX's refusal right after its prompt");
    assert_eq!(find(&log, b"** Run case").len(), 1, "only XX refuses");
    assert!(at[0] < xx[0] && xx[0] < at[1]);

    // X ran EXEC anyway (AVL quirk: LCERR is never set): its iteration
    // header and the failed trim come after the shared table and before XX.
    let iter = find(&log, b"\n iter d(alpha)   d(beta)");
    assert_eq!(iter.len(), 1);
    let fail = find(&log, b"\n Cannot trim.  Beta too large.");
    assert_eq!(fail.len(), 1);
    assert!(at[0] < iter[0] && iter[0] < fail[0] && fail[0] < xx[0]);
}

#[test]
fn message_numbers_are_twelve_wide() {
    // gfortran's list-directed default integer is 12 wide, then one blank
    // before the next item (' ...' adds its own).
    assert!(shared_constraint_message(999).starts_with(" ** Run case         999  ...\n"));
    assert!(shared_constraint_message(25).starts_with(" ** Run case          25  ...\n"));
    assert_eq!(shared_constraint_message(7).lines().count(), 3);
}

#[test]
fn no_reference_run_case_shares_a_constraint() {
    let (mut samples, mut cases) = (0, 0);
    let mut dirs: Vec<_> = std::fs::read_dir(outputs_dir())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("avl.log").is_file())
        .collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().unwrap().to_str().unwrap().to_string();
        let log = lf(std::fs::read(dir.join("avl.log")).unwrap());
        assert!(
            find(&log, b"Cannot impose a constraint").is_empty(),
            "{name}"
        );
        let case = load(&runs_dir().join(format!("{name}.avl"))).unwrap();
        match &case.run {
            RunFile::Read { tables: t, .. } => {
                for (n, icon) in t.icon[..t.nrun].iter().enumerate() {
                    assert!(shared_constraints(icon).is_empty(), "{name} case {}", n + 1);
                    cases += 1;
                }
            }
            _ => {
                // RUNINI: every variable on its own constraint.
                let n = icon_len(&case.avl) - 5;
                let icon: Vec<usize> = (1..=5).chain(11..=10 + n).collect();
                assert!(shared_constraints(&icon).is_empty(), "{name}");
                cases += 1;
            }
        }
        samples += 1;
    }
    assert_eq!((samples, cases), COUNTS);
}

/// Variables of a file: the five flight variables and one per control
/// (the rows `variable_table` prints).
fn icon_len(file: &volar_io::avl::AvlFile) -> usize {
    String::from_utf8(volar_geom::input::variable_table(file))
        .unwrap()
        .lines()
        .filter(|l| l.contains("->"))
        .count()
}

/// A file with three controls (8 variables, 13 constraints).
fn three_controls() -> volar_io::avl::AvlFile {
    let src = "Three controls\n0.0\n0 0 0.0\n1 1 1\n0 0 0\n\
               SURFACE\nW\n2 1.0 2 1.0\n\
               SECTION\n0 0 0 1 0\nCONTROL\nflap 1.0 0.7 0 0 0 1\n\
               CONTROL\naileron 1.0 0.7 0 0 0 1\n\
               SECTION\n0 1 0 1 0\nCONTROL\nelevator 1.0 0.7 0 0 0 1\n";
    volar_io::avl::parse_avl(src).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// The refused variables are exactly CONLST's `**` rows, and none are
    /// refused exactly when every variable has a constraint of its own.
    #[test]
    fn shared_matches_conlst_marks(icon in proptest::collection::vec(1usize..=13, 8)) {
        let file = three_controls();
        let table = String::from_utf8(
            constraint_table(&file, &icon, &[0.0; 13]).unwrap(),
        ).unwrap();
        let marked: Vec<usize> = table
            .lines()
            .filter(|l| l.contains("->"))
            .enumerate()
            .filter(|(_, l)| l.ends_with("**  "))
            .map(|(i, _)| i + 1)
            .collect();
        let shared = shared_constraints(&icon);
        prop_assert_eq!(&shared, &marked);
        let mut sorted = icon.clone();
        sorted.sort_unstable();
        sorted.dedup();
        prop_assert_eq!(shared.is_empty(), sorted.len() == icon.len());
        prop_assert!(shared.len() != 1, "a shared constraint has two users");
    }
}
