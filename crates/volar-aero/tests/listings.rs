//! T723: `volar_aero::SolvedState::listing` gives every MRF file of the six
//! solver samples' first run case as AVL wrote it: labels and layout byte
//! for byte, numbers to 1e-10 of each line's largest (the `out*_text.rs`
//! tests check the text listings, and FS's MRF file, against the writers
//! they call one by one). FB's name lines carry the body names where AVL
//! wrote NUL bytes; FS is left to `outstrp_text.rs`, which knows AVL's noisy
//! centres of pressure. The hinge-moment table (text) is checked here too.
//!
//! T725: the same for the sideslipped state of T390 (vanilla and bd), where
//! FS is checked too (no strip there has a noisy centre of pressure).
//!
//! T728: the same for run case 2 of bd and supra (T727), at the state
//! AVL's own ST of case 2 prints, with case 2's run-file values (CDo).

mod common;

use common::{
    Source, assert_lines_covered, compare_mrf, load_case, printed_point, solved, unsigned_zeros,
};
use volar_aero::{AxisOptions, Listing, SolvedState};
use volar_testdata::{
    CASE2_CASES, CommandFormat, SIDESLIP_CASES, SOLVER_CASES, command_output, workspace_root,
};

const MRF_TOL: f64 = 1e-10;
/// Hinge-moment numbers against AVL's, relative to the sample's largest.
const HM_TOL: f64 = 1e-12;
/// Hinge-table lines (all, byte for byte with glibc's libm).
const HM_LINES: (usize, usize) = (60, 51);
/// The same at the sideslipped state.
const HM_LINES_S: (usize, usize) = (20, 20);
/// The same at run case 2 of bd and supra.
const HM_LINES_2: (usize, usize) = (20, 18);

/// AVL's MRF file of a listing (run case 1: FT and ST from the main
/// session).
fn avl_mrf(src: Source, which: Listing) -> String {
    match which {
        Listing::Ft | Listing::St if !src.sideslip && !src.second => {
            let path = workspace_root()
                .join("reference/outputs")
                .join(src.name)
                .join(format!("{}-1.txt", which.command()));
            String::from_utf8(std::fs::read(path).unwrap())
                .unwrap()
                .replace("\r\n", "\n")
        }
        _ => src.output(CommandFormat::Mrf, which.command()),
    }
}

/// Checks every MRF file of one state and its hinge-moment table; returns
/// (files, hinge lines, hinge lines byte for byte).
fn check(src: Source) -> (usize, usize, usize) {
    let name = &src.label();
    let (case, mesh) = load_case(src.name);
    let run = src.run_index();
    let p = printed_point(&case, &src.st(), run, name);
    let sol = solved(&case, &mesh, &p, run, true).unwrap();
    let state = SolvedState {
        case: &case,
        mesh: &mesh,
        point: &p,
        solution: &sol,
        run_case: run,
        axes: AxisOptions::default(),
    };
    let mut files = 0;
    for which in Listing::ALL.into_iter().filter(|l| l.has_mrf()) {
        // Run case 1's FS file has noisy centres of pressure: left to
        // outstrp_text.rs. The sideslipped state has none.
        if which == Listing::Fs && !src.sideslip {
            continue;
        }
        let mut avl = avl_mrf(src, which);
        if which == Listing::Fb {
            let mut names = mesh.bodies.iter().map(|b| b.name.trim_matches(' '));
            avl = avl
                .lines()
                .map(|l| {
                    if l == "\0".repeat(40) {
                        names.next().unwrap().to_string()
                    } else {
                        l.to_string()
                    }
                })
                .map(|l| l + "\n")
                .collect();
            assert!(names.next().is_none(), "{name}: body names");
        }
        let what = format!("{name} {}", which.command());
        compare_mrf(&what, &state.mrf(which).unwrap(), &avl, MRF_TOL);
        files += 1;
    }
    // The hinge-moment table: AVL's layout byte for byte, its words
    // exactly and its numbers to HM_TOL of the sample's largest hinge
    // moment (an undeflected aileron's moments are rounding noise).
    let text = src.output(CommandFormat::Text, "hm");
    let mine = state.text(Listing::Hm);
    assert_eq!(mine.lines().count(), text.lines().count(), "{name} hm");
    let numbers = |l: &str| -> Vec<f64> {
        l.split_whitespace()
            .filter_map(|t| t.parse::<f64>().ok())
            .collect()
    };
    let peak = text
        .lines()
        .flat_map(&numbers)
        .map(f64::abs)
        .fold(0.0, f64::max);
    let mut exact = 0;
    for (g, w) in mine.lines().zip(text.lines()) {
        if unsigned_zeros(g) == unsigned_zeros(w) {
            exact += 1;
            continue;
        }
        assert_eq!(g.len(), w.len(), "{name} hm: {g:?} vs {w:?}");
        let words = |l: &str| -> Vec<String> {
            l.split_whitespace()
                .filter(|t| t.parse::<f64>().is_err())
                .map(str::to_string)
                .collect()
        };
        assert_eq!(words(g), words(w), "{name} hm");
        let (gn, wn) = (numbers(g), numbers(w));
        assert_eq!(gn.len(), wn.len(), "{name} hm: {g:?} vs {w:?}");
        for (a, b) in gn.iter().zip(&wn) {
            assert!((a - b).abs() <= HM_TOL * peak, "{name} hm: {g:?} vs {w:?}");
        }
    }
    (files, text.lines().count(), exact)
}

/// Sums `check` over samples: (files, hinge lines, byte for byte).
fn check_all(sources: impl Iterator<Item = Source<'static>>) -> (usize, usize, usize) {
    sources
        .map(check)
        .fold((0, 0, 0), |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2))
}

#[test]
fn every_mrf_listing_is_avls() {
    let (files, lines, exact) = check_all(SOLVER_CASES.into_iter().map(Source::first));
    assert_lines_covered("hinge tables", (lines, exact), HM_LINES);
    assert_eq!(files, 60);
}

/// T725: all eleven MRF files at the sideslipped state of T390 (vanilla
/// and bd), FS included, and the hinge tables.
#[test]
fn every_sideslipped_mrf_listing_is_avls() {
    let (files, lines, exact) = check_all(SIDESLIP_CASES.into_iter().map(Source::sideslipped));
    assert_lines_covered("hinge tables", (lines, exact), HM_LINES_S);
    assert_eq!(files, 22);
}

/// T728: all MRF files of run case 2 of bd and supra (T727, FS left to
/// outstrp_text.rs as for case 1), and the hinge tables.
#[test]
fn every_case_2_mrf_listing_is_avls() {
    let (files, lines, exact) = check_all(CASE2_CASES.into_iter().map(Source::second_case));
    assert_lines_covered("hinge tables", (lines, exact), HM_LINES_2);
    assert_eq!(files, 20);
}

#[test]
fn the_commands_are_the_reference_files_names() {
    let names: Vec<&str> = Listing::ALL.iter().map(|l| l.command()).collect();
    let mrf: Vec<&str> = Listing::ALL
        .iter()
        .filter(|l| l.has_mrf())
        .map(|l| l.command())
        .collect();
    assert_eq!(mrf.len(), 11);
    assert!(!mrf.contains(&"fsb"));
    assert_eq!(
        names,
        [
            "ft", "st", "sm", "sb", "fn", "fs", "fsb", "fe", "fb", "hm", "cn", "vm"
        ]
    );
    for name in &names {
        assert!(
            command_output("vanilla", CommandFormat::Text, name).is_ok(),
            "{name}"
        );
    }
}
