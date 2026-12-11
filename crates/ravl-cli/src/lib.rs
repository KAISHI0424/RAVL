//! RAVL's command-line program as a library: its argument definitions
//! ([`cli`]), for the `ravl` binary and for tools that document it, and
//! the MRF comparison behind `ravl diff-mrf` ([`mrf_diff`]), and the run
//! cases' linear dynamics behind `ravl modes` and `ravl response`
//! ([`dynamics`]).

pub mod cli;
pub mod dynamics;
pub mod mrf_diff;
