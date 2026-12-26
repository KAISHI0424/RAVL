//! Mode animation from a run file, for the GUI: trim a run case as MODE's
//! `N` command does, build its eigenmodes and return every mode's frames
//! (`volar_dyn::animation::session_frames`) with each mode's name and time
//! scales.

use crate::exec::{AxisOptions, DirectError, Session, TrimError, case_constraints};
use crate::modeinputs::sys_inputs;
use volar_dyn::animation::{ModeFrame, session_frames};
use volar_dyn::eigen::{EigenError, Mode, eigenmodes};
use volar_dyn::modemenu::ModeSession;
use volar_dyn::modetime::FrameError;
use volar_dyn::names::{ModeInfo, mode_infos};
use volar_dyn::sysmat::{Missing, ip, refusal_text, sysmat};
use volar_geom::mesh::Mesh;
use volar_io::avl::AvlFile;
use volar_io::case::RunFile;

/// MODE's `EXEC` iterations (`NITER = 10` in MODE's `N` command).
pub const MODE_ITERATIONS: usize = 10;

/// One run case's animation: its modes, their names and time scales, and
/// every mode's frames.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeAnimation {
    /// The eigenmodes, in `eigenmodes`' order.
    pub modes: Vec<Mode>,
    /// Each mode's name and time scales.
    pub infos: Vec<ModeInfo>,
    /// Each mode's frames.
    pub frames: Vec<Vec<ModeFrame>>,
}

/// Why [`mode_animation`] gave no animation.
#[derive(Debug, Clone, PartialEq)]
pub enum AnimationError {
    /// No run file was read, so the run case has no parameters (mass,
    /// speed) for `SYSMAT`.
    NoRunFile,
    /// The run case is not in the run tables.
    Case(DirectError),
    /// The trim failed.
    Trim(TrimError),
    /// `SYSMAT` refused the run case (no mass, inertia or speed); the run
    /// case's index from 0 and what is missing.
    System(usize, Vec<Missing>),
    /// The eigenmodes could not be computed.
    Eigen(EigenError),
    /// The session's `T` settings give no frame times.
    Frames(FrameError),
}

impl std::fmt::Display for AnimationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRunFile => write!(
                f,
                "no run file was read: the mode animation needs a run case"
            ),
            Self::Case(e) => write!(f, "{e}"),
            Self::Trim(e) => write!(f, "{e}"),
            Self::System(ir, m) => write!(f, "{}", refusal_text(*ir, m).trim_start()),
            Self::Eigen(e) => write!(f, "{}", e.0),
            Self::Frames(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AnimationError {}

/// Run case `ir` (from 0) of `run` trimmed in `session` with
/// [`MODE_ITERATIONS`] (as MODE's `N`), its system matrices from the
/// trimmed state, its eigenmodes, and every mode's frames at
/// `mode_session`'s `T` movie frames; `unitl` is the mass file's length
/// unit (`None` without a mass file: no apparent mass, as in AVL) and `deldes` the design variables' values (AVL's `DELDES`, zero
/// past its end).
///
/// # Errors
/// [`AnimationError`] when no run file was read, the run case does not exist, the trim fails,
/// `SYSMAT` refuses the case, the eigenmodes fail or the frame settings
/// are invalid.
pub fn mode_animation(
    session: &mut Session,
    file: &AvlFile,
    mesh: &Mesh,
    run: &RunFile,
    (ir, deldes): (usize, &[f64]),
    unitl: impl Into<Option<f64>>,
    mode_session: &ModeSession,
) -> Result<ModeAnimation, AnimationError> {
    let RunFile::Read { tables, .. } = run else {
        return Err(AnimationError::NoRunFile);
    };
    let constraints =
        case_constraints(run, &file.header, mesh.n_controls, ir).map_err(AnimationError::Case)?;
    let mut deldes = deldes.to_vec();
    deldes.resize(mesh.n_designs, 0.0);
    let trimmed = session
        .exec(
            file,
            mesh,
            &constraints,
            &deldes,
            MODE_ITERATIONS,
            AxisOptions::default(),
        )
        .map_err(AnimationError::Trim)?;
    let inp = sys_inputs(file, mesh, tables.parval[ir], unitl, &trimmed.solution);
    let a = sysmat(&inp).map_err(|m| AnimationError::System(ir, m))?.a;
    let vee = inp.parval[ip::VEE];
    let modes = eigenmodes(&a, vee, inp.bref, inp.unitl).map_err(AnimationError::Eigen)?;
    let infos = mode_infos(&modes, vee);
    let frames = session_frames(mode_session, &modes, &inp.parval, inp.bref, inp.unitl)
        .map_err(AnimationError::Frames)?;
    Ok(ModeAnimation {
        modes,
        infos,
        frames,
    })
}
