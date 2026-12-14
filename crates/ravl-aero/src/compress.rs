//! Compressibility estimates for the strips (RAVL's own, not in AVL;
//! improvement plan C2): the critical Mach number from Korn's equation
//! with simple sweep theory, as Mason gives it (W. H. Mason, *Analytic
//! Models for Technology Integration in Aircraft Design*, AIAA 90-3262,
//! 1990, after D. Korn, 1975):
//!
//! ```text
//! M_dd = kappa / cos L - (t/c) / cos^2 L - cl / (10 cos^3 L)
//! M_cr = M_dd - (0.1 / 80)^(1/3)
//! ```
//!
//! with `L` the sweep of the quarter-chord line, `t/c` and `cl` normal to
//! the freestream as the strip has them, and `kappa` the airfoil
//! technology factor (0.87 for a conventional section, 0.95 for a
//! supercritical one). The second line is Lock's empirical drag rise
//! `cd = 20 (M - M_cr)^4` solved for the point where `d cd / dM = 0.1`.

use ravl_geom::mesh::{Mesh, Strip};

/// Korn's technology factor of a conventional (NACA 6-series) section.
pub const KAPPA_CONVENTIONAL: f64 = 0.87;

/// Korn's technology factor of a supercritical section.
pub const KAPPA_SUPERCRITICAL: f64 = 0.95;

/// `M_dd - M_cr`: `(0.1 / 80)^(1/3)` from Lock's drag rise.
#[must_use]
pub fn drag_rise_offset() -> f64 {
    (0.1f64 / 80.0).cbrt()
}

/// Korn's drag-divergence Mach number with sweep `sweep` (radians) for a
/// section of thickness ratio `t_over_c` at lift coefficient `cl` and
/// technology factor `kappa`.
#[must_use]
pub fn drag_divergence_mach(cl: f64, t_over_c: f64, sweep: f64, kappa: f64) -> f64 {
    let c = sweep.cos();
    kappa / c - t_over_c / (c * c) - cl / (10.0 * c * c * c)
}

/// The critical Mach number: [`drag_divergence_mach`] less
/// [`drag_rise_offset`].
#[must_use]
pub fn critical_mach(cl: f64, t_over_c: f64, sweep: f64, kappa: f64) -> f64 {
    drag_divergence_mach(cl, t_over_c, sweep, kappa) - drag_rise_offset()
}

/// The size of the sweep (radians, 0 to pi/2; Korn's equation takes
/// only its cosine, so aft and forward sweep are alike) of `strip`'s
/// quarter-chord line, from its two edges: the angle between the line
/// from one edge's quarter chord to the other's and the y-z plane. A
/// YDUPLICATE image has the sweep of its original. 0 for a strip of zero
/// width.
#[must_use]
pub fn quarter_chord_sweep(strip: &Strip) -> f64 {
    let x1 = strip.le_left.x + 0.25 * strip.chord_left;
    let x2 = strip.le_right.x + 0.25 * strip.chord_right;
    let dy = strip.le_right.y - strip.le_left.y;
    let dz = strip.le_right.z - strip.le_left.z;
    let span = dy.hypot(dz);
    if span == 0.0 {
        return 0.0;
    }
    (x2 - x1).abs().atan2(span)
}

/// [`critical_mach`] of every strip of `mesh` at its lift coefficient
/// `cl[j]` and thickness ratio `t_over_c[j]`, with the strip's
/// [`quarter_chord_sweep`] and one `kappa`.
///
/// # Panics
/// If `cl` or `t_over_c` does not hold one value per strip.
#[must_use]
pub fn strip_critical_machs(mesh: &Mesh, cl: &[f64], t_over_c: &[f64], kappa: f64) -> Vec<f64> {
    assert_eq!(cl.len(), mesh.strips.len(), "one cl per strip");
    assert_eq!(t_over_c.len(), mesh.strips.len(), "one t/c per strip");
    mesh.strips
        .iter()
        .zip(cl.iter().zip(t_over_c))
        .map(|(s, (&c, &t))| critical_mach(c, t, quarter_chord_sweep(s), kappa))
        .collect()
}
