//! T3078: every refused `[[parameter]]` and `[[derived]]` table of a sweep
//! file (`sweep_refusals`), the first being what `parse_sweep` refuses the
//! file with.

use proptest::prelude::*;
use volar_io::sweep::{SweepError, parse_sweep, parse_sweep_beside, sweep_refusals};
use volar_testdata::runs_dir;

const NAMES: &str = "names no header value (Mach, Sref, Cref, Bref, Xref, Yref, Zref, Zsym, CDp), \
                     SURFACE or BODY";

/// Good over AVL's supra.avl; every table is one line and a header.
const GOOD: &str = "[sweep]
model = 'supra.avl'
sampling = 'zip'
[[parameter]]
path = 'Inner Wing.section1.chord'
values = [1, 2]
[[parameter]]
path = 'alpha'
start = 0
stop = 4
count = 2
[[parameter]]
path = 'elevator'
values = [0, 3]
[[derived]]
path = 'Sref'
expr = '3 * Inner Wing.section1.chord'
[[derived]]
path = 'Cref'
expr = 'Inner Wing.section1.chord + alpha / 9'
[output]
columns = ['CL', 'CD']
";

fn told(text: &str) -> Vec<(usize, String)> {
    let all = sweep_refusals(text, Some(&runs_dir()));
    all.into_iter().map(|e| (e.line, e.message)).collect()
}

/// `GOOD` with each `(from, to)` changed at its one place.
fn changed(changes: &[(&str, &str)]) -> String {
    let mut text = GOOD.to_string();
    for (from, to) in changes {
        assert_eq!(text.matches(from).count(), 1, "{from}");
        text = text.replace(from, to);
    }
    text
}

fn want(list: &[(usize, &str)]) -> Vec<(usize, String)> {
    list.iter().map(|(n, m)| (*n, (*m).to_string())).collect()
}

#[test]
fn every_refused_table_is_told() {
    assert_eq!(told(GOOD), []);
    // Three faults: two that the reading finds, one that the model does.
    let text = changed(&[
        ("values = [0, 3]", "values = []"),
        ("path = 'alpha'", "path = 'alhpa'"),
        ("3 * Inner", "3 * * Inner"),
        // The refused parameters are still parameters.
        ("+ alpha / 9", "+ alhpa / 9 - elevator"),
    ]);
    let alhpa = "`alhpa` is not a run-case variable, control or design variable; did you mean \
                 `alpha`?";
    let stars = "`expr`: `*` at column 5 starts no number, parameter path or `(`; did you mean \
                 `Inner Wing.section1.chord`?";
    assert_eq!(
        told(&text),
        want(&[(14, "`values` is empty"), (7, alhpa), (17, stars)])
    );
    // Without the model its fault is not known.
    let alone = sweep_refusals(&text, None);
    let alone: Vec<usize> = alone.iter().map(|e| e.line).collect();
    assert_eq!(alone, [14, 17]);

    // The reading's order: the counts, then the expressions, then the output.
    let text = changed(&[
        ("values = [0, 3]", "values = [0, 3, 6]"),
        ("path = 'Cref'", "path = 'beta'"),
        ("['CL', 'CD']", "['CL', 'CL']"),
    ]);
    assert_eq!(
        told(&text),
        want(&[
            (
                12,
                "sampling = \"zip\" needs equal counts: `elevator` has 3, \
                 `Inner Wing.section1.chord` has 2"
            ),
            (
                18,
                "derived path `beta` must be a model value, not a run-case, control or design \
                 variable"
            ),
            (22, "column `CL` is listed twice"),
        ])
    );

    // A wrong parameter that both expressions name rightly is told once.
    let wrong = format!("`Innr Wing.section1.chord` {NAMES}; did you mean `Inner Wing`?");
    let text = changed(&[("path = 'Inner Wing", "path = 'Innr Wing")]);
    assert_eq!(told(&text), want(&[(4, &wrong)]));
    // Without the model both expressions are at fault.
    let lines: Vec<usize> = (sweep_refusals(&text, None).iter())
        .map(|e| e.line)
        .collect();
    assert_eq!(lines, [17, 20]);

    // A parameter whose path can't be read may be the one an expression has.
    let text = changed(&[("path = 'alpha'", "path = 3")]);
    assert_eq!(
        told(&text),
        want(&[(8, "`path` must be a non-empty string")])
    );

    // What isn't a sweep file at all has one refusal.
    for (text, line) in [
        ("[sweep\n", 1),
        ("", 1),
        ("[sweep]\nnope = 1\nmodel = 3\n", 2),
        ("[sweep]\nmodel = 'supra.avl'\n", 1),
    ] {
        let lines: Vec<usize> = told(text).iter().map(|(n, _)| *n).collect();
        assert_eq!(lines, [line], "{text:?}");
    }
}

/// The first refusal is `parse_sweep`'s (`parse_sweep_beside`'s with the
/// folder), none for a file it reads, and none is told twice.
fn holds(text: &str) {
    let dir = runs_dir();
    let strict: [Result<_, SweepError>; 2] = [parse_sweep(text), parse_sweep_beside(text, &dir)];
    let all = [sweep_refusals(text, None), sweep_refusals(text, Some(&dir))];
    for (k, (strict, all)) in strict.iter().zip(&all).enumerate() {
        match strict {
            Ok(_) if k == 0 => assert!(all.is_empty(), "{all:?}\n{text}"),
            Ok(_) => {}
            Err(e) => assert_eq!(all.first(), Some(e), "{text}"),
        }
        for (i, e) in all.iter().enumerate() {
            assert!(!all[..i].contains(e), "{e} twice\n{text}");
        }
        let rest = &all[1.min(all.len())..];
        assert!(rest.is_sorted_by_key(|e| e.line), "{all:?}\n{text}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    /// With lines of the file left out, doubled and swapped, and letters
    /// left out.
    #[test]
    fn the_first_is_the_readers(
        edits in prop::collection::vec((0usize..4, 0usize..22, 0usize..40), 1..5),
    ) {
        let mut lines: Vec<String> = GOOD.lines().map(String::from).collect();
        for (kind, at, letter) in edits {
            let at = at % lines.len();
            match kind {
                0 => {
                    lines.remove(at);
                }
                1 => lines.insert(at, lines[at].clone()),
                2 => {
                    let other = letter % lines.len();
                    lines.swap(at, other);
                }
                _ => {
                    let n = lines[at].len();
                    if n > 0 {
                        lines[at].remove(letter % n);
                    }
                }
            }
        }
        holds(&(lines.join("\n") + "\n"));
    }
}
