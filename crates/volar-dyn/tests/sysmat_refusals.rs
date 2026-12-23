//! T858: SYSMAT's and APPMAT's refusals as AVL prints them, against the
//! recorded MODE session `tests/data/modezero/zero.log` (plane's run case
//! with zero velocity and mass, and with zero Ixx, Iyy and a negative Izz;
//! how it was made is in the README there).

use volar_dyn::sysmat::{Missing, SysInputs, appmat, refusal_text, sysmat};
use volar_io::case::{RunFile, load};
use volar_testdata::workspace_root;

/// SYSMAT's inputs with run case `ir`'s parameters; the rest is not read
/// before the checks.
fn inputs(parval: &[f64; 30]) -> SysInputs {
    SysInputs {
        parval: *parval,
        unitl: 1.0,
        sref: 1.0,
        cref: 1.0,
        bref: 1.0,
        amass: [[0.0; 3]; 3],
        ainer: [[0.0; 3]; 3],
        vinf: [1.0, 0.0, 0.0],
        wrot: [0.0; 3],
        cftot: [0.0; 3],
        cmtot: [0.0; 3],
        cftot_u: [[0.0; 3]; 6],
        cmtot_u: [[0.0; 3]; 6],
        cftot_d: vec![[0.0; 3]; 3],
        cmtot_d: vec![[0.0; 3]; 3],
    }
}

/// The text of `log` from the line after "Run case  N..." and its EXEC
/// lines (to the first blank line) up to the blank line before SYSSHO's
/// column names.
fn refusal_in_log(log: &str, ir: usize) -> String {
    let head = format!("\n Run case{ir:>3}...\n");
    let at = log.find(&head).unwrap() + head.len();
    let rest = &log[at..];
    // EXEC's iteration lines end at the first blank line.
    let start = rest.find("\n\n").unwrap() + 1;
    let end = rest.find("\n\n      u         w").unwrap() + 1;
    rest[start..end].to_string()
}

#[test]
fn refusals_byte_for_byte() {
    let dir = workspace_root().join("tests/data/modezero");
    let log = std::fs::read_to_string(dir.join("zero.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let case = load(&dir.join("zero.avl")).unwrap();
    let RunFile::Read { tables: t, .. } = &case.run else {
        panic!("zero.run is read");
    };
    assert_eq!(t.nrun, 3);
    assert!(sysmat(&inputs(&t.parval[0])).is_ok());
    let s2 = sysmat(&inputs(&t.parval[1])).unwrap_err();
    assert_eq!(s2, [Missing::Velocity, Missing::Mass]);
    let a3 = appmat(&inputs(&t.parval[2]), [0.0; 12]).unwrap_err();
    assert_eq!(a3, [Missing::Ixx, Missing::Iyy, Missing::Izz]);
    for (ir, missing) in [(2, &s2), (3, &a3)] {
        let want = refusal_in_log(&log, ir);
        assert_eq!(refusal_text(ir, missing), want, "run case {ir}");
    }
    assert_eq!(
        refusal_text(2, &s2),
        "\n ** Zero Velocity.  Specify with run file or M menu\n\n \
         ** Zero Mass.  Specify with mass file or M menu\n\n \
         Eigenmodes not computed for run case           2\n"
    );
}

/// After a refusal MODE prints the matrices it already held: case 1's.
#[test]
fn a_refused_case_prints_the_previous_matrices() {
    let log = std::fs::read_to_string(workspace_root().join("tests/data/modezero/zero.log"))
        .unwrap()
        .replace("\r\n", "\n");
    let blocks: Vec<&str> = log
        .split("\n      u         w")
        .skip(1)
        .map(|b| &b[..b.find("\n\n").unwrap()])
        .collect();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0], blocks[1]);
    assert_eq!(blocks[0], blocks[2]);
}
