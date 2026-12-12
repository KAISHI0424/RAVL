//! RAVL theory cross-check (Phase 8b).
//!
//! Textbook formulas in [`analytic`], and tests in `tests/` that compare RAVL
//! with them. RAVL's porting tests compare it with AVL; these tests compare it
//! with physics, so they catch a mistake that AVL and RAVL would share.
//!
//! Only used by tests; never a dependency of the shipped crates. The plan,
//! with the list of checks, is linked from `docs/theory/README.md`.

pub mod analytic;
pub mod body_field;
pub mod plots;
pub mod wings;
