//! AVL run-case files (`.run`): reading them as AVL's `RUNGET` (`avl.f`).
//!
//! - [`lines`]: which lines start a run case, which are constraint or
//!   parameter lines, and which are ignored (task T180).

pub mod lines;
