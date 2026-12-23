//! Mesh convergence on request (T1051, improvement plan R1): solve a
//! model at its own vortex counts and at twice them, and estimate the
//! discretization error by Richardson extrapolation. A VOLAR addition, not
//! in AVL; it costs a second setup, so nothing runs it unless asked.
//!
//! A vortex lattice's lift converges about like `1/N` (first order in the
//! vortex spacing, see docs/theory/tunnel-corrections.md), so with `CL1`
//! at the file's counts and `CL2` at twice them
//!
//! ```text
//! CL_ext = CL2 + (CL2 - CL1) / (2^p - 1),   p = 1
//! error  = |CL_ext - CL2|
//! ```

use std::path::Path;

use volar_io::avl::AvlFile;

use crate::exec::{OperatingPoint, SolveError, solve};

/// The model with `factor` times its vortex counts: every surface's
/// `Nchordwise`, its `Nspanwise` (or each section's), and every body's
/// node count. Spacing parameters are kept.
#[must_use]
pub fn refined(file: &AvlFile, factor: i32) -> AvlFile {
    let mut f = file.clone();
    for s in &mut f.surfaces {
        s.n_chord *= factor;
        if let Some(sp) = &mut s.span {
            sp.n_span *= factor;
        }
        for sec in &mut s.sections {
            if let Some(sp) = &mut sec.span {
                sp.n_span *= factor;
            }
        }
    }
    for b in &mut f.bodies {
        b.n_body *= factor;
    }
    f
}

/// A Richardson estimate of one coefficient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// At the file's vortex counts.
    pub coarse: f64,
    /// At twice them.
    pub fine: f64,
    /// `fine + (fine - coarse)` (first order).
    pub extrapolated: f64,
    /// `|extrapolated - fine|`: the fine mesh's estimated error.
    pub error: f64,
}

impl Estimate {
    /// The estimate of a coefficient from its coarse and fine values.
    #[must_use]
    pub fn new(coarse: f64, fine: f64) -> Self {
        let extrapolated = fine + (fine - coarse);
        Self {
            coarse,
            fine,
            extrapolated,
            error: (extrapolated - fine).abs(),
        }
    }
}

/// The lift and induced-drag estimates of a state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Convergence {
    /// `CLtot`.
    pub cl: Estimate,
    /// `CDind` (total drag less viscous drag).
    pub cdi: Estimate,
}

/// Solves `point` on the file's mesh and on the mesh at twice the vortex
/// counts ([`refined`]; `dir` is the folder airfoil files are read from)
/// and gives the Richardson estimates. Two setups, so call it only when
/// asked.
///
/// # Errors
/// A mesh that cannot be built, and [`solve`]'s errors.
pub fn check(
    file: &AvlFile,
    dir: &Path,
    point: &OperatingPoint,
) -> Result<Convergence, ConvergenceError> {
    let at = |f: &AvlFile| -> Result<(f64, f64), ConvergenceError> {
        let mesh = volar_geom::mesh::Mesh::from_avl(f, dir, false)
            .map_err(|e| ConvergenceError::Mesh(e.to_string()))?;
        let s =
            solve(f, &mesh, point, &vec![0.0; mesh.n_designs]).map_err(ConvergenceError::Solve)?;
        Ok((s.totals.loads.cl, s.totals.loads.cd - s.totals.cdv))
    };
    let (c1, d1) = at(file)?;
    let (c2, d2) = at(&refined(file, 2))?;
    Ok(Convergence {
        cl: Estimate::new(c1, c2),
        cdi: Estimate::new(d1, d2),
    })
}

/// Why [`check`] failed.
#[derive(Debug)]
pub enum ConvergenceError {
    /// A mesh could not be built (the message).
    Mesh(String),
    /// A solve failed.
    Solve(SolveError),
}

impl std::fmt::Display for ConvergenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mesh(m) => write!(f, "mesh: {m}"),
            Self::Solve(e) => write!(f, "solve: {e}"),
        }
    }
}

impl std::error::Error for ConvergenceError {}
