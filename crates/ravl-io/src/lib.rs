//! RAVL input/output: AVL input file parsers and writers.

pub mod avl;
pub mod coords;
pub mod fortran_fmt;
pub mod lexer;
pub mod mass;
pub mod text;
pub mod userio;
mod warning;

pub use warning::{Warning, first_non_ascii_line, non_ascii_warning};

/// Name of this crate, used to check that the workspace builds.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_is_set() {
        assert_eq!(CRATE_NAME, "ravl-io");
    }
}
