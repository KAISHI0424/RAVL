//! RAVL aerodynamics: vortex-lattice influence, solution and forces.

pub mod aic;
pub mod bdforc;
pub mod body;
pub mod body_setup;
pub mod cdcl;
pub mod dermatb;
pub mod dermatm;
pub mod dermats;
pub mod exec;
pub mod freestream;
pub mod gamsum;
pub mod gdcalc;
pub mod getvm;
pub mod hinge;
pub mod influence;
pub mod lattice;
pub mod linsolve;
pub mod listings;
pub mod mach;
pub mod mrf;
pub mod oper;
pub mod operx;
pub mod options;
pub mod outbody;
pub mod outele;
pub mod outhinge;
pub mod outsb;
pub mod outst;
pub mod outstrpb;
pub mod outsurf;
pub mod outtot;
pub mod refmenu;
pub mod sfforc;
pub mod totals;
pub mod tpforc;
pub mod trimmenu;
pub mod unit;
pub mod velsum;
pub mod vortex;

pub use aic::{Aic, core_size, image_planes, normalwash_aic, normalwash_aic_serial};
pub use bdforc::{BodyForce, bodies_total_u, body_force, body_forces};
pub use body::{
    BodyLine, SegmentStrength, SourceDoubletVelocity, UNIT_COMPONENTS, srdset, srdset_after,
    srdset_layout, srdvelc, vsrd, vsrd_par,
};
pub use body_setup::{BodyVelocities, body_lines, body_velocities, source_core};
pub use cdcl::{PolarOrderError, cdcl};
pub use dermatb::{BodyAxisDeriv, BodyAxisDerivatives, body_axis_derivatives};
pub use dermatm::{BodyMomentDerivatives, body_moment_derivatives};
pub use dermats::{
    ForceDerivatives, MomentDerivatives, StabilityDeriv, StabilityRates, StabilitySummary,
    VariableDerivative, force_derivatives, moment_derivatives, stability_rates, stability_summary,
    variable_derivatives,
};
pub use exec::{
    AxisOptions, CaseOutcome, CoreItem, DirectError, OperatingPoint, Prepared, RunConstraints,
    Session, Solution, SolveError, TRIM_DMAX, TRIM_EPS, TRIM_ITERATIONS, TrimError, TrimLimit,
    TrimOptions, TrimStep, Trimmed, body_setup_reference, case_constraints, clamp_core,
    constraint_residuals, exec, exec_fast_with_setup, exec_with_options, exec_with_setup,
    newton_system, newton_system_with, operating_point, references, session_body_reference, solve,
    solve_with_body_setup, store_converged, trim_listing,
};
pub use freestream::{Freestream, vinfab};
pub use gamsum::{Circulation, Flow, body_strengths, gamsum};
pub use gdcalc::{
    control_state_rhs, control_state_solutions, design_state_rhs, design_state_solutions,
};
pub use getvm::{ShearHeader, ShearStation, SurfaceShear, shear_bending, shear_bending_text};
pub use hinge::{HingeMoment, hinge_moments};
pub use influence::{CoreSize, FieldPoint, Horseshoe, ImagePlanes, vvor, vvor_par};
pub use lattice::{bound_points, control_points, horseshoes};
pub use linsolve::{CONDITION_WARNING, ConditionWarning, Lu, LuError};
pub use listings::{Listing, NoMrfFile, SolvedState};
pub use mach::{MachError, prandtl_glauert};
pub use mrf::{
    body_axis_derivatives_mrf, body_forces_mrf, body_moment_derivatives_mrf, element_forces_mrf,
    hinge_moments_mrf, shear_bending_mrf, spanload_mrf, stability_derivatives_mrf,
    strip_forces_mrf, surface_forces_mrf, total_forces_mrf,
};
pub use outbody::{BodyForceHeader, BodyForceRow, body_force_row, body_forces_text};
pub use outele::{ElementRow, ElementStrip, ElementSurface, element_blocks, element_forces_text};
pub use outhinge::{HingeRow, hinge_moment_dimensional, hinge_table};
pub use outsb::body_axis_derivatives_text;
pub use outst::{VariableColumn, body_moment_derivatives_text, stability_derivatives_text};
pub use outstrpb::{BodyStripRow, BodyStripSurface, body_strip_blocks, strip_forces_body_text};
pub use outsurf::{
    SpanloadRow, StripForceRow, SurfaceForceRow, SurfaceStrips, spanload_rows, spanload_text,
    strip_force_blocks, strip_forces_text, surface_force_rows, surface_forces_text,
};
pub use outtot::{
    TotalForceHeader, TotalForceValues, axis_type, total_force_values, total_forces_text,
};
pub use sfforc::{
    Derivs, Loads, LoadsDeriv, NearField, References, StabilityForce, StripDeriv, StripForce,
    StripLocal, StripViscous, SurfaceLocal, VortexForce, VortexState, add_viscous, derivs_totals,
    stability_force, strip_derivs, strip_force, strip_forces, strip_local, strip_viscous,
    strips_derivs, strips_local, strips_viscous, surface_derivs, surface_loads, surface_local,
    surface_totals, surfaces_derivs, surfaces_loads, surfaces_local, vortex_force, vortex_forces,
    vortex_forces_with,
};
pub use totals::{Totals, aero_totals, surface_viscous_drag};
pub use tpforc::{
    FarField, FarFieldValues, PgMatrix, StripCirculation, TraceStrip, TraceVelocity, far_field,
    pg_matrix, strip_circulations, trace_velocities, trefftz_trace,
};
pub use unit::{
    UNITS, UnitSolutions, all_unit_solutions, control_unit_rhs, control_unit_solutions,
    design_unit_rhs, design_unit_solutions, unit_rhs, unit_solutions,
};
pub use velsum::{
    PointVelocities, UnitVelocities, Velocities, VelocityMatrices, unit_velocities,
    velocity_matrices, velsum, velsum_fast,
};
pub use vortex::vorvelc;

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
