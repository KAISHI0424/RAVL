//! Which `.mass` file a command reads (T1671): the one beside the `.avl`
//! file, as AVL's start-up reads it, unless `--mass FILE` named another.
//!
//! `volar` runs one command per process, so the option is kept for the
//! process: [`set`] once before the command runs, and every place that
//! reads the mass file asks [`path_for`].

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use volar_io::case::companion_path;

static OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// `--mass FILE`: read `path` instead of the `.mass` file beside the
/// `.avl` file, for the rest of the process. A second call is ignored.
pub fn set(path: PathBuf) {
    let _ = OVERRIDE.set(path);
}

/// The `.mass` file for the configuration at `avl`: the `--mass` file if
/// one was [`set`], else the one beside it ([`companion_path`]).
#[must_use]
pub fn path_for(avl: &Path) -> PathBuf {
    OVERRIDE
        .get()
        .cloned()
        .unwrap_or_else(|| companion_path(avl, "mass"))
}
