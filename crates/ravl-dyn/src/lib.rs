//! RAVL flight dynamics: trim, mass properties and eigenmodes.

pub mod autil;
pub mod eigen;
pub mod listing;
pub mod runchk;
pub mod sysmat;

pub use autil::{Mat3, Tensor3, m3inv, rateki3, rotens3};
pub use eigen::{
    Complex, ETOL, EigData, EigFileError, EigenError, Eigenvalue, Mode, eig_file, eigenmodes,
    eigenvalues, read_eig_file,
};
pub use listing::{mode_list, run_list, sys_text};
pub use runchk::{ill_posed_message, run_check};
pub use sysmat::{Missing, NSYS, StateSpace, SysInputs, appmat, sysmat};

/// Name of this crate, used to check that the workspace builds.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_is_set() {
        assert_eq!(CRATE_NAME, "ravl-dyn");
    }
}
