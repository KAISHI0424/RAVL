//! RAVL's command-line program as a library: its argument definitions
//! ([`cli`]), for the `ravl` binary and for tools that document it, and
//! the MRF comparison behind `ravl diff-mrf` ([`mrf_diff`]), and the run
//! cases' linear dynamics behind `ravl modes` and `ravl response`
//! ([`dynamics`]), and the log comparison of `ravl replay --check`
//! ([`logcheck`]), and the Parquet form of a sweep's CSV behind
//! `ravl sweep --parquet` ([`sweep_parquet`]), and how `ravl trim` and
//! `ravl modes` edit a run case for their targets ([`trim_edit`]), and
//! which `.mass` file a command reads ([`mass_file`]), and the per-case
//! JSON of `ravl modes --json` ([`modes_json`]).

pub mod cli;
pub mod dynamics;
pub mod logcheck;
pub mod mass_file;
pub mod modes_json;
pub mod mrf_diff;
#[cfg(feature = "parquet")]
pub mod sweep_parquet;
pub mod sweep_trims;
pub mod trim_edit;
