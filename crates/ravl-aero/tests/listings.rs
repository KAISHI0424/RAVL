//! T723: `ravl_aero::SolvedState::listing` gives every MRF file of the six
//! solver samples' first run case as AVL wrote it: labels and layout byte
//! for byte, numbers to 1e-10 of each line's largest (the `out*_text.rs`
//! tests check the text listings, and FS's MRF file, against the writers
//! they call one by one). FB's name lines carry the body names where AVL
//! wrote NUL bytes; FS is left to `outstrp_text.rs`, which knows AVL's noisy
//! centres of pressure. The hinge-moment table (text) is checked here too.

mod common;

use common::{assert_lines_covered, compare_mrf, load_case, printed_point, solved, unsigned_zeros};
use ravl_aero::{AxisOptions, Listing, SolvedState};
use ravl_testdata::{CommandFormat, SOLVER_CASES, command_output, reference_case, workspace_root};

const MRF_TOL: f64 = 1e-10;
/// Hinge-moment numbers against AVL's, relative to the sample's largest.
const HM_TOL: f64 = 1e-12;
/// Hinge-table lines (all, byte for byte with glibc's libm).
const HM_LINES: (usize, usize) = (60, 51);

/// AVL's MRF file of a listing (FT and ST from the main session).
fn avl_mrf(name: &str, which: Listing) -> String {
    let raw = match which {
        Listing::Ft | Listing::St => {
            let path = workspace_root()
                .join("reference/outputs")
                .join(name)
                .join(format!("{}-1.txt", which.command()));
            String::from_utf8(std::fs::read(path).unwrap()).unwrap()
        }
        _ => command_output(name, CommandFormat::Mrf, which.command()).unwrap(),
    };
    raw.replace("\r\n", "\n")
}

#[test]
fn every_mrf_listing_is_avls() {
    let mut files = 0;
    let (mut hm_exact, mut hm_noisy) = (0, 0);
    for name in SOLVER_CASES {
        let (case, mesh) = load_case(name);
        let st = &reference_case(name).unwrap().stability[0];
        let p = printed_point(&case, st, 0, name);
        let sol = solved(&case, &mesh, &p, 0, true).unwrap();
        let state = SolvedState {
            case: &case,
            mesh: &mesh,
            point: &p,
            solution: &sol,
            run_case: 0,
            axes: AxisOptions::default(),
        };
        for which in Listing::ALL {
            if which == Listing::Fs {
                continue;
            }
            let mut avl = avl_mrf(name, which);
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
            compare_mrf(&what, &state.listing(which, true), &avl, MRF_TOL);
            files += 1;
        }
        // The hinge-moment table: AVL's layout byte for byte, its words
        // exactly and its numbers to HM_TOL of the sample's largest hinge
        // moment (an undeflected aileron's moments are rounding noise).
        let text = command_output(name, CommandFormat::Text, "hm")
            .unwrap()
            .replace("\r\n", "\n");
        let mine = state.listing(Listing::Hm, false);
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
        for (g, w) in mine.lines().zip(text.lines()) {
            if unsigned_zeros(g) == unsigned_zeros(w) {
                hm_exact += 1;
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
            hm_noisy += 1;
        }
    }
    assert_lines_covered("hinge tables", (hm_exact + hm_noisy, hm_exact), HM_LINES);
    assert_eq!(files, 60);
}

#[test]
fn the_commands_are_the_reference_files_names() {
    let names: Vec<&str> = Listing::ALL.iter().map(|l| l.command()).collect();
    assert_eq!(
        names,
        [
            "ft", "st", "sm", "sb", "fn", "fs", "fe", "fb", "hm", "cn", "vm"
        ]
    );
    for name in &names {
        assert!(
            command_output("vanilla", CommandFormat::Text, name).is_ok(),
            "{name}"
        );
    }
}
