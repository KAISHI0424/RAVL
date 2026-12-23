//! T1874: `RunTables::copy_case` (AVL's RCOPY, aoper.f) copies one run
//! case's constraints, constraint values, parameters and title into
//! another, leaves every other case and `nrun` alone, and copying a case
//! onto itself changes nothing.

use proptest::prelude::*;
use volar_io::run::read::RunTables;

/// Tables with every entry of every case distinct (seeded by `seed`).
fn filled(n_controls: usize, seed: u32) -> RunTables {
    let mut t = RunTables::zeroed(n_controls);
    t.nrun = 7;
    for ir in 0..t.icon.len() {
        let base = f64::from(seed) + 1000.0 * ir as f64;
        for (k, v) in t.icon[ir].iter_mut().enumerate() {
            *v = (ir * 31 + k * 7 + seed as usize) % 13;
        }
        for (k, v) in t.conval[ir].iter_mut().enumerate() {
            *v = base + k as f64 + 0.25;
        }
        for (k, v) in t.parval[ir].iter_mut().enumerate() {
            *v = -base - k as f64 - 0.5;
        }
        t.titles[ir] = (ir % 3 != 0).then(|| format!("case {ir} of {seed}"));
    }
    t
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]

    #[test]
    fn copy_case_copies_one_case(
        n_controls in 0usize..6,
        seed in 0u32..1000,
        to in 1usize..=25,
        from in 1usize..=25,
    ) {
        let before = filled(n_controls, seed);
        let mut t = before.clone();
        t.copy_case(to, from);
        prop_assert_eq!(t.nrun, before.nrun);
        for ir in 0..t.icon.len() {
            let src = if ir == to - 1 { from - 1 } else { ir };
            prop_assert_eq!(&t.icon[ir], &before.icon[src]);
            prop_assert_eq!(&t.conval[ir], &before.conval[src]);
            prop_assert_eq!(t.parval[ir], before.parval[src]);
            prop_assert_eq!(&t.titles[ir], &before.titles[src]);
        }
        // Copying the source onto itself changes nothing.
        let mut same = before.clone();
        same.copy_case(from, from);
        prop_assert_eq!(same, before);
    }
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn copy_case_past_the_tables_panics() {
    let mut t = RunTables::zeroed(1);
    let n = t.icon.len();
    t.copy_case(n + 1, 1);
}
