//! RAVL aerodynamics: vortex-lattice influence, solution and forces.

pub mod freestream;

pub use freestream::{Freestream, vinfab};

/// Name of this crate, used to check that the workspace builds.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_is_set() {
        assert_eq!(CRATE_NAME, "ravl-aero");
    }
}
