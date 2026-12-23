//! The check MODE runs before each run case's eigenmodes (`RUNCHK`).

/// True when no two variables of the run case use the same constraint
/// (`icon` holds `ICON(IV)` of every variable, flight variables then
/// controls). MODE skips a run case that fails with
/// [`ill_posed_message`] and computes no eigenvalues for it.
// Ported from AVL 3.52 amode.f: RUNCHK
pub fn run_check(icon: &[usize]) -> bool {
    icon.iter()
        .enumerate()
        .all(|(iv, ic)| icon.iter().enumerate().all(|(jv, jc)| iv == jv || ic != jc))
}

/// What MODE's `N` and `C` commands print for a run case (from 1) that
/// fails [`run_check`]: one list-directed line (a leading blank, the
/// run-case number 12 wide).
// Ported from AVL 3.52 amode.f: MODE (N/C: '** Skipping ill-posed run case')
pub fn ill_posed_message(ir: usize) -> String {
    format!(" ** Skipping ill-posed run case{ir:>12}\n")
}

#[cfg(test)]
mod tests {
    use super::{ill_posed_message, run_check};

    #[test]
    fn shared_and_distinct_constraints() {
        assert!(run_check(&[]));
        assert!(run_check(&[3]));
        assert!(run_check(&[1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!run_check(&[6, 6]));
        assert!(!run_check(&[1, 2, 3, 4, 5, 6, 7, 1]));
        assert_eq!(
            ill_posed_message(7),
            " ** Skipping ill-posed run case           7\n"
        );
        assert_eq!(
            ill_posed_message(1234),
            " ** Skipping ill-posed run case        1234\n"
        );
    }
}
