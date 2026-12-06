//! AVL run-case files (`.run`) and run cases.
//!
//! - [`lines`]: which lines start a run case, which are constraint or
//!   parameter lines, and which are ignored (task T180).
//! - [`tables`]: the variables, constraints and parameters of a run case,
//!   their names, keys, units and defaults (task T057).

pub mod lines;
pub mod tables;
