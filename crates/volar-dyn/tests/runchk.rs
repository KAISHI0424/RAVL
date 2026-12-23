//! T845: RUNCHK, the check MODE runs before each run case's eigenmodes.
//! Every reference run case passes. The recorded session
//! `tests/data/runchk/supra-shared.log` (supra, run case 2 driven to share
//! CL between alpha and beta, then MODE > 0 > N > W; how it was made is in
//! the README next to it) shows AVL's message for case 2 byte for byte,
//! and its eigenvalue file holds exactly the cases that pass.

use proptest::prelude::*;
use volar_dyn::runchk::{ill_posed_message, run_check};
use volar_io::case::{RunFile, load};
use volar_testdata::{parse_eig, runs_dir, sample_cases, workspace_root};

fn find(hay: &[u8], needle: &[u8]) -> Vec<usize> {
    (0..=hay.len().saturating_sub(needle.len()))
        .filter(|&i| hay[i..].starts_with(needle))
        .collect()
}

/// A recorded log as AVL wrote it (a Windows checkout adds CR).
fn lf(text: &str) -> Vec<u8> {
    text.replace("\r\n", "\n").into_bytes()
}

#[test]
fn every_sample_run_case_passes() {
    let (mut samples, mut cases) = (0, 0);
    for name in sample_cases() {
        let Ok(case) = load(&runs_dir().join(format!("{name}.avl"))) else {
            continue;
        };
        let RunFile::Read { tables: t, .. } = &case.run else {
            continue;
        };
        for (ir, icon) in t.icon.iter().enumerate().take(t.nrun) {
            assert!(run_check(icon), "{name} run case {}: {icon:?}", ir + 1);
            cases += 1;
        }
        samples += 1;
    }
    // The loadable samples with a .run file and their run cases (the
    // others start with RUNINI's table, one constraint per variable).
    assert_eq!((samples, cases), (16, 50));
}

#[test]
fn mode_skips_the_shared_case_as_avl_prints_it() {
    let dir = workspace_root().join("tests/data/runchk");
    let log = lf(&std::fs::read_to_string(dir.join("supra-shared.log")).unwrap());
    let case = load(&runs_dir().join("supra.avl")).unwrap();
    let RunFile::Read { tables: t, .. } = &case.run else {
        panic!("supra has a .run file");
    };
    assert_eq!(t.nrun, 5);
    let mut icons = t.icon[..5].to_vec();
    assert_eq!(icons[1][0], 6, "supra's case 2 drives alpha by CL");
    // `b c 0.5` on run case 2: beta -> CL, shared with alpha.
    icons[1][1] = 6;
    let passed: Vec<usize> = (1..=5).filter(|&ir| run_check(&icons[ir - 1])).collect();
    assert_eq!(passed, [1, 3, 4, 5]);

    // The message once, for case 2 only, as its own line.
    let msg = ill_posed_message(2);
    assert_eq!(msg, " ** Skipping ill-posed run case           2\n");
    assert_eq!(find(&log, format!("\n{msg}").as_bytes()).len(), 1);
    assert_eq!(find(&log, b"ill-posed").len(), 1);

    // W wrote the eigenvalues of exactly the cases that passed.
    let eig = parse_eig(&std::fs::read_to_string(dir.join("supra-shared.eig")).unwrap()).unwrap();
    let mut runs: Vec<usize> = eig.iter().map(|e| e.run_case).collect();
    runs.dedup();
    assert_eq!(runs, passed);
    assert_eq!(eig.len(), 32, "8 modes for each of the 4 cases");
}

proptest! {
    /// RUNCHK fails exactly when some constraint index repeats.
    #[test]
    fn fails_iff_an_index_repeats(icon in prop::collection::vec(1usize..12, 0..14)) {
        let mut sorted = icon.clone();
        sorted.sort_unstable();
        sorted.dedup();
        prop_assert_eq!(run_check(&icon), sorted.len() == icon.len());
    }
}
