//! Closed-form results from aerodynamic theory.
//!
//! Each function names its source: book, edition and section. Keep these
//! independent of VOLAR's ported code, so a test that compares the two is a
//! real cross-check.

use std::f64::consts::PI;

/// Tangential speed induced by a 2-D point vortex of circulation `gamma` at
/// distance `r`: `|gamma| / (2 pi r)`.
///
/// Source: J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., section
/// 3.14 (vortex flow), `V_theta = -Gamma / (2 pi r)` with Anderson's
/// clockwise-positive circulation; this function returns the magnitude.
///
/// `r` must be positive; `r = 0` gives infinity, as the formula does.
pub fn point_vortex_speed(gamma: f64, r: f64) -> f64 {
    gamma.abs() / (2.0 * PI * r)
}

/// Velocity `(u, v)` at `(x, y)` induced by a 2-D point vortex of circulation
/// `gamma` at the origin, with counter-clockwise circulation positive:
/// `u = -gamma y / (2 pi r^2)`, `v = gamma x / (2 pi r^2)`.
///
/// Source: as [`point_vortex_speed`]; the sign follows the right-hand rule
/// about +z, the convention AVL uses for its vortex filaments.
pub fn point_vortex_velocity(gamma: f64, x: f64, y: f64) -> [f64; 2] {
    let r2 = x * x + y * y;
    let k = gamma / (2.0 * PI * r2);
    [-k * y, k * x]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// Velocity at `p` induced by a straight vortex segment from `a` to `b` with
/// circulation `gamma` (right-hand rule about a to b), in incompressible flow
/// with no core:
///
/// ```text
/// V = gamma / (4 pi) * (r1 x r2) / |r1 x r2|^2 * r0 . (r1/|r1| - r2/|r2|)
/// r0 = b - a,  r1 = p - a,  r2 = p - b
/// ```
///
/// Source: J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed.,
/// section 10.4.5 (vortex line segment); the Biot-Savart law itself is in
/// chapter 2.
///
/// Returns zero on the segment's line, where the formula is singular.
pub fn segment_velocity(p: [f64; 3], a: [f64; 3], b: [f64; 3], gamma: f64) -> [f64; 3] {
    let r0 = sub(b, a);
    let r1 = sub(p, a);
    let r2 = sub(p, b);
    let c = cross(r1, r2);
    let c2 = dot(c, c);
    if c2 == 0.0 {
        return [0.0; 3];
    }
    let (n1, n2) = (norm(r1), norm(r2));
    let k = gamma / (4.0 * PI) / c2
        * (r0[0] * (r1[0] / n1 - r2[0] / n2)
            + r0[1] * (r1[1] / n1 - r2[1] / n2)
            + r0[2] * (r1[2] / n1 - r2[2] / n2));
    [k * c[0], k * c[1], k * c[2]]
}

/// Velocity at `p` induced by a semi-infinite straight vortex that starts at
/// `a` and runs to infinity along the unit vector `e`, with circulation
/// `gamma` (right-hand rule about `e`), incompressible, no core:
///
/// ```text
/// |V| = gamma / (4 pi h) * (1 + cos t1),   direction e x (p - a) / h
/// h = |e x (p - a)|,  cos t1 = e . (p - a) / |p - a|
/// ```
///
/// This is the segment formula's `(cos t1 - cos t2) / h` with `t2 = pi` at
/// infinity. Source: Katz and Plotkin, 2nd ed. (the
/// `cos beta1 - cos beta2` form of the Biot-Savart law, chapter 2) and the
/// horseshoe elements of chapter 12.
///
/// Returns zero on the line, where the formula is singular.
pub fn semi_infinite_velocity(p: [f64; 3], a: [f64; 3], e: [f64; 3], gamma: f64) -> [f64; 3] {
    let r = sub(p, a);
    let c = cross(e, r);
    let h2 = dot(c, c);
    if h2 == 0.0 {
        return [0.0; 3];
    }
    let k = gamma / (4.0 * PI) * (1.0 + dot(e, r) / norm(r)) / h2;
    [k * c[0], k * c[1], k * c[2]]
}

/// Velocity at `p` induced by a horseshoe vortex of circulation `gamma`: a
/// trailing leg from x = +infinity to `a`, the bound leg from `a` to `b`
/// (only if `bound`), and a trailing leg from `b` back to x = +infinity, all
/// with the same circulation. Incompressible, no core.
///
/// Source: Katz and Plotkin, 2nd ed., chapter 12 (horseshoe vortex as the
/// element of the vortex-lattice method); the legs are
/// [`segment_velocity`] and [`semi_infinite_velocity`].
pub fn horseshoe_velocity(
    p: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    bound: bool,
    gamma: f64,
) -> [f64; 3] {
    let x = [1.0, 0.0, 0.0];
    // From infinity to a = minus the leg from a to infinity.
    let la = semi_infinite_velocity(p, a, x, -gamma);
    let lb = semi_infinite_velocity(p, b, x, gamma);
    let ab = if bound {
        segment_velocity(p, a, b, gamma)
    } else {
        [0.0; 3]
    };
    [
        la[0] + ab[0] + lb[0],
        la[1] + ab[1] + lb[1],
        la[2] + ab[2] + lb[2],
    ]
}

/// Far-field velocity at `p` of a 3-D vortex doublet (a small closed vortex
/// ring) at the origin with moment `m` = circulation × area × unit normal
/// (right-hand rule about the ring):
///
/// ```text
/// V = 1 / (4 pi) * (3 (m . r^) r^ - m) / r^3
/// ```
///
/// A small closed vortex ring and a doublet of the same moment give the same
/// far field. Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed.,
/// section 10.4 (the equivalence of a vortex ring and a doublet panel) and
/// section 3.5 (the 3-D doublet).
pub fn doublet_velocity(p: [f64; 3], m: [f64; 3]) -> [f64; 3] {
    let r = norm(p);
    let rh = [p[0] / r, p[1] / r, p[2] / r];
    let mr = dot(m, rh);
    let k = 1.0 / (4.0 * PI * r * r * r);
    [
        k * (3.0 * mr * rh[0] - m[0]),
        k * (3.0 * mr * rh[1] - m[1]),
        k * (3.0 * mr * rh[2] - m[2]),
    ]
}

/// Area of a trapezoidal wing panel with parallel root and tip chords
/// `c_root` and `c_tip`, `length` apart (measured along the span, in the
/// panel's own plane): `length (c_root + c_tip) / 2`.
///
/// Source: D. P. Raymer, *Aircraft Design: A Conceptual Approach*, 6th ed.,
/// chapter 4 (wing geometry: the trapezoidal reference wing).
pub fn trapezoid_area(c_root: f64, c_tip: f64, length: f64) -> f64 {
    0.5 * length * (c_root + c_tip)
}

/// Mean aerodynamic chord of a trapezoidal panel, `∫c² dy / ∫c dy`:
/// `(2/3) c_root (1 + λ + λ²) / (1 + λ)` with taper ratio
/// `λ = c_tip / c_root`. Written as `(2/3) (cr² + cr ct + ct²) / (cr + ct)`
/// so that `c_root = 0` works too.
///
/// Source: as [`trapezoid_area`] (Raymer, chapter 4, the MAC formula).
pub fn trapezoid_mac(c_root: f64, c_tip: f64) -> f64 {
    2.0 / 3.0 * (c_root * c_root + c_root * c_tip + c_tip * c_tip) / (c_root + c_tip)
}

/// Lift slope (per radian) of an elliptic wing of aspect ratio `ar` by
/// Prandtl's lifting-line theory with thin-airfoil sections, at the
/// compressibility factor `beta = sqrt(1 - M²)`:
/// `2π AR / (AR β + 2)`. At β = 1 this is the incompressible
/// `2π AR / (AR + 2)`; for β < 1 it is the Göthert (Prandtl-Glauert)
/// rule applied to the wing: the incompressible slope of a wing of aspect
/// ratio AR β, divided by β.
///
/// Source: J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed.,
/// chapter 5 (lifting-line theory, the elliptic wing: `a = a0 / (1 +
/// a0/(π AR))`) and chapter 11 (the Prandtl-Glauert rule).
pub fn elliptic_lift_slope(ar: f64, beta: f64) -> f64 {
    2.0 * PI * ar / (ar * beta + 2.0)
}

/// Helmbold's lift slope (per radian) of an unswept wing of aspect ratio
/// `ar` with thin-airfoil sections, at `beta = sqrt(1 - M²)`:
/// `2π AR / (2 + sqrt(AR² β² + 4))`, the low-aspect-ratio extension of
/// lifting-line theory, with the Prandtl-Glauert rule as for
/// [`elliptic_lift_slope`].
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (Helmbold's equation) and chapter 11; the same form with β is the
/// DATCOM subsonic lift-curve slope for zero sweep.
pub fn helmbold_lift_slope(ar: f64, beta: f64) -> f64 {
    2.0 * PI * ar / (2.0 + (ar * ar * beta * beta + 4.0).sqrt())
}

/// The Helmbold-Diederich lift slope (per radian) of a swept wing of
/// aspect ratio `ar`, half-chord sweep `sweep_half_chord` (radians) and
/// thin-airfoil sections (`κ = a0/2π = 1`), at `beta = sqrt(1 - M²)`:
/// `2π AR / (2 + sqrt(AR² β² (1 + tan²Λ½ / β²) + 4))`. At zero sweep it is
/// [`helmbold_lift_slope`].
///
/// Source: USAF DATCOM, section 4.1.3.2 (subsonic lift-curve slope);
/// Raymer, *Aircraft Design: A Conceptual Approach*, chapter 12.
pub fn helmbold_diederich_lift_slope(ar: f64, sweep_half_chord: f64, beta: f64) -> f64 {
    let t = sweep_half_chord.tan();
    let b2 = beta * beta;
    2.0 * PI * ar / (2.0 + (ar * ar * b2 * (1.0 + t * t / b2) + 4.0).sqrt())
}

/// Roll damping `Clp` (per `pb/2V`) of an untwisted elliptic wing of aspect
/// ratio `ar` with thin-airfoil sections (`a0 = 2π`), from lifting-line
/// theory: `−π AR / (4 (AR + 4))`.
///
/// Source: the lifting-line (monoplane) equation solved in Fourier terms
/// (Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5) for the
/// antisymmetric twist `α = (pb/2V) 2y/b` of a rolling wing (Etkin and
/// Reid, *Dynamics of Flight*, 3rd ed., chapter 5); for the elliptic chord
/// only the `sin 2θ` term is excited. [`lifting_line_roll_damping`] gives
/// the same for any planform.
pub fn elliptic_roll_damping(ar: f64) -> f64 {
    -PI * ar / (4.0 * (ar + 4.0))
}

/// Roll damping `Clp` (per `pb/2V`) of an untwisted wing of aspect ratio
/// `ar` from Prandtl's lifting-line theory with `a0 = 2π`, for the chord
/// shape `chord(η)` (any scale; `η = |2y/b|` from 0 at the root to 1 at the
/// tip). The monoplane equation
/// `Σ A_n sin nθ (sin θ + n μ) = μ α sin θ`, `μ = c a0 / (4 b)`, with
/// `y = −(b/2) cos θ`, is collocated at `n_terms` equally spaced angles
/// and `Cl = (π AR / 4) A_2`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (the general lifting-line solution); Etkin and Reid, *Dynamics of
/// Flight*, 3rd ed., chapter 5 (roll damping).
pub fn lifting_line_roll_damping(chord: impl Fn(f64) -> f64, ar: f64, n_terms: usize) -> f64 {
    lifting_line_rolling_moment(chord, ar, |eta| eta, n_terms)
}

/// Rolling moment coefficient `Cl` (right wing down positive, as AVL's
/// standard axes) of an untwisted wing of aspect ratio `ar` and chord shape
/// `chord(|η|)`, from Prandtl's lifting-line theory with `a0 = 2π`, when
/// each section's angle of attack changes by `twist(η)` radians, `η = 2y/b`
/// from −1 (left tip) to 1 (right tip). Only the antisymmetric part of
/// `twist` makes a rolling moment. Solved as in
/// [`lifting_line_roll_damping`] (`twist(η) = η`, per unit `pb/2V`).
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5;
/// Etkin and Reid, *Dynamics of Flight*, 3rd ed., chapter 5 (roll damping,
/// and the dihedral effect, where sideslip β on dihedral Γ adds `±β Γ`).
pub fn lifting_line_rolling_moment(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
) -> f64 {
    let a = lifting_line_coefficients(chord, ar, twist, n_terms);
    PI * ar / 4.0 * a[1]
}

/// Span load `c cl / (CL c̄)` at `η` of a wing of aspect ratio `ar` and
/// chord shape `chord(|η|)` whose sections sit at angle of attack
/// `twist(η)` (`a0 = 2π`), from Prandtl's lifting line: `c cl = 2Γ/V`
/// with `Γ = 2 b V Σ A_n sin nθ`, `CL = π AR A_1`, `c̄ = b/AR`, so the
/// load is `4 Σ A_n sin nθ / (π A_1)`, `η = −cos θ` (it integrates to 2
/// over `−1 ≤ η ≤ 1`).
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5.
pub fn lifting_line_span_load(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
    eta: f64,
) -> f64 {
    let a = lifting_line_coefficients(chord, ar, twist, n_terms);
    let th = (-eta).acos();
    let sum: f64 = a
        .iter()
        .enumerate()
        .map(|(k, an)| an * ((k + 1) as f64 * th).sin())
        .sum();
    4.0 * sum / (PI * a[0])
}

/// Velocity `[u, v, w]` at `p` of the source line of a body whose axis
/// height and radius are given at stations `axis = [x, z, R]` (x
/// increasing, y = 0, piecewise linear), per unit axial speed: sources of
/// density `dS/dx`, `S = π R²` ([`slender_body_velocity`]'s displacement
/// part, all three components), by `steps` midpoint steps.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., section
/// 3.3 (3D point source); Ashley and Landahl, *Aerodynamics of Wings and
/// Bodies*, chapter 6.
pub fn source_line_velocity(axis: &[[f64; 3]], p: [f64; 3], steps: u32) -> [f64; 3] {
    let at = |x: f64| {
        let k = axis
            .windows(2)
            .position(|w| w[1][0] >= x)
            .unwrap_or(axis.len() - 2);
        let (a, b) = (axis[k], axis[k + 1]);
        let t = (x - a[0]) / (b[0] - a[0]);
        (a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]))
    };
    let (x0, x1) = (axis[0][0], axis[axis.len() - 1][0]);
    let h = (x1 - x0) / f64::from(steps);
    let mut v = [0.0; 3];
    for k in 0..steps {
        let xm = x0 + (f64::from(k) + 0.5) * h;
        let (zm, _) = at(xm);
        let (_, ra) = at(xm - 0.5 * h);
        let (_, rb) = at(xm + 0.5 * h);
        let d = [p[0] - xm, p[1], p[2] - zm];
        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let q = PI * (rb * rb - ra * ra) / (4.0 * PI * r2 * r2.sqrt());
        for (vi, di) in v.iter_mut().zip(d) {
            *vi += q * di;
        }
    }
    v
}

/// Velocity `[u, v, w]` at `p` of the crossflow doublet line of a body
/// with stations `axis = [x, z, R]` (as [`source_line_velocity`]), per
/// unit crossflow speed along z: 3D doublets of density `−2π R²` along z
/// ([`slender_body_velocity`]'s crossflow part, all three components).
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., section
/// 3.5 (3D doublet); Ashley and Landahl, *Aerodynamics of Wings and
/// Bodies*, chapter 6.
pub fn doublet_line_velocity(axis: &[[f64; 3]], p: [f64; 3], steps: u32) -> [f64; 3] {
    let at = |x: f64| {
        let k = axis
            .windows(2)
            .position(|w| w[1][0] >= x)
            .unwrap_or(axis.len() - 2);
        let (a, b) = (axis[k], axis[k + 1]);
        let t = (x - a[0]) / (b[0] - a[0]);
        (a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]))
    };
    let (x0, x1) = (axis[0][0], axis[axis.len() - 1][0]);
    let h = (x1 - x0) / f64::from(steps);
    let mut v = [0.0; 3];
    for k in 0..steps {
        let xm = x0 + (f64::from(k) + 0.5) * h;
        let (zm, rm) = at(xm);
        let d = [p[0] - xm, p[1], p[2] - zm];
        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let r3 = r2 * r2.sqrt();
        // Doublet m e_z: v = m (3 (e_z . d) d / r^2 - e_z) / (4 pi r^3).
        let m = -2.0 * PI * rm * rm * h / (4.0 * PI * r3);
        for (j, vj) in v.iter_mut().enumerate() {
            let ez = if j == 2 { 1.0 } else { 0.0 };
            *vj += m * (3.0 * d[2] * d[j] / r2 - ez);
        }
    }
    v
}

/// Lift coefficient (on the wing's own area) of a wing of aspect ratio
/// `ar` and chord shape `chord(|η|)` whose sections sit at angle of
/// attack `twist(η)` radians (`a0 = 2π`), from Prandtl's lifting line:
/// `CL = π AR A_1`, with the coefficients collocated as in
/// [`lifting_line_span_load`]. For a constant `twist = α` on an
/// elliptic wing this is `2π α / (1 + 2/AR)`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5.
pub fn lifting_line_lift(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
) -> f64 {
    PI * ar * lifting_line_coefficients(chord, ar, twist, n_terms)[0]
}

/// Schrenk's approximate span load `c cl / (CL c̄)` of an untwisted wing
/// with chord `chord(|η|)` (any scale): the mean of the planform and the
/// ellipse of the same area, `(c/c̄ + (4/π) √(1 − η²)) / 2`.
///
/// Source: Schrenk, "A simple approximation method for obtaining the
/// spanwise lift distribution", NACA TM 948, 1940.
pub fn schrenk_span_load(chord: impl Fn(f64) -> f64, eta: f64) -> f64 {
    // Mean chord over the half span by the midpoint rule in η = sin t.
    let m = 4000u32;
    let h = PI / 2.0 / f64::from(m);
    let mean: f64 = (0..m)
        .map(|k| {
            let t = (f64::from(k) + 0.5) * h;
            chord(t.sin()) * t.cos() * h
        })
        .sum();
    0.5 * (chord(eta.abs()) / mean + 4.0 / PI * (1.0 - eta * eta).max(0.0).sqrt())
}

/// Induced yawing moment coefficient `Cn` (nose right positive, standard
/// axes) of a wing of aspect ratio `ar` and chord shape `chord(|η|)` whose
/// sections sit at angle of attack `twist(η)` radians (`a0 = 2π`), from
/// Prandtl's lifting line: each section's induced drag `ρ V Γ α_i` acts at
/// its span station, so `Cn = −(π AR/4) Σ (2n + 1) A_n A_(n+1)` (the
/// product of the symmetric and antisymmetric loads: the adverse yaw of
/// an aileron on a lifting wing).
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (the Fourier lifting line and its induced drag); Phillips, *Mechanics
/// of Flight*, 2nd ed., chapter 1 (induced yawing moment of ailerons).
pub fn lifting_line_yawing_moment(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
) -> f64 {
    let a = lifting_line_coefficients(chord, ar, twist, n_terms);
    let sum: f64 = a
        .windows(2)
        .enumerate()
        .map(|(k, w)| (2 * k + 3) as f64 * w[0] * w[1])
        .sum();
    -PI * ar / 4.0 * sum
}

/// Roll due to yaw rate over lift, `Cl_r / CL` (per `r b/2V`, standard
/// axes), of an untwisted wing of aspect ratio `ar` and chord shape
/// `chord(|η|)` (`a0 = 2π`), from Prandtl's lifting line. A yaw rate about
/// the stability z axis adds `u = −r y` along the free stream, so each
/// section's flow angle is unchanged while its speed is `V + u`. Two
/// terms follow:
/// - the Kutta-Joukowski force `ρ u Γ0` of the symmetric load, which
///   gives `(A1 + A3)/(8 A1)` (`1/8` for the elliptic load);
/// - the circulation's response to the boundary condition
///   `Γ ∝ (V + u) α`, an antisymmetric twist `α r̂ η` of the same shape
///   as a rolling wing's, which gives `α |Clp|` with the lifting-line
///   [`lifting_line_roll_damping`], so `|Clp| / (π AR A1)` over `CL`.
///
/// Strip theory (each term undamped by the downwash) gives `1/3` for the
/// rectangular wing and `1/4` for the elliptic; this tends to those as
/// the aspect ratio grows. For the elliptic wing it is
/// `1/8 + (AR + 2)/(8 (AR + 4))`.
///
/// Source: Etkin and Reid, *Dynamics of Flight*, 3rd ed., chapter 5
/// (`Cl_r` of a wing by strip theory); Anderson, *Fundamentals of
/// Aerodynamics*, 6th ed., chapter 5 (the Fourier lifting line).
pub fn lifting_line_roll_due_to_yaw_rate(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    n_terms: usize,
) -> f64 {
    let a = lifting_line_coefficients(&chord, ar, |_| 1.0, n_terms);
    let direct = (a[0] + a[2]) / (8.0 * a[0]);
    let twist = -lifting_line_roll_damping(&chord, ar, n_terms) / (PI * ar * a[0]);
    direct + twist
}

/// Yaw due to roll rate over lift, `Cn_p / CL` (per `p b/2V`, standard
/// axes), of an untwisted wing of aspect ratio `ar` and chord shape
/// `chord(|η|)` (`a0 = 2π`), from Prandtl's lifting line. A roll rate adds
/// the normal velocity `p y`, which turns the local flow, so two terms:
/// - the symmetric load's force tilts with the rotation's upwash (forward
///   on the wing going down): `−(A1 + A3)/(8 A1)` (`−1/8` elliptic, the
///   strip-theory value of that wing);
/// - the induced drag of the rolling wing's antisymmetric load against
///   the symmetric one ([`lifting_line_yawing_moment`] of the twist
///   `α + p̂ η`, its part linear in `p̂`); for the elliptic wing
///   `3/(4 (AR + 4))`.
///
/// For the elliptic wing the sum is `−1/8 + 3/(4 (AR + 4))`.
///
/// Source: Etkin and Reid, *Dynamics of Flight*, 3rd ed., chapter 5
/// (`Cn_p` of a wing: the tilt of the lift vector by the roll rate);
/// Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5 (the
/// Fourier lifting line and its induced drag).
pub fn lifting_line_yaw_due_to_roll_rate(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    n_terms: usize,
) -> f64 {
    let a = lifting_line_coefficients(&chord, ar, |_| 1.0, n_terms);
    let cl = PI * ar * a[0];
    let tilt = -(a[0] + a[2]) / (8.0 * a[0]);
    // Cn is bilinear in the symmetric and antisymmetric loads, so the
    // central difference in the roll rate is exact.
    let plus = lifting_line_yawing_moment(&chord, ar, |eta| 1.0 + eta, n_terms);
    let minus = lifting_line_yawing_moment(&chord, ar, |eta| 1.0 - eta, n_terms);
    tilt + (plus - minus) / 2.0 / cl
}

/// Yaw damping over lift squared, `Cn_r / CL²` (per `r b/2V`, standard
/// axes), of an untwisted wing of aspect ratio `ar` and chord shape
/// `chord(|η|)` (`a0 = 2π`) with no profile drag, from Prandtl's lifting
/// line. A yaw rate about the stability z axis adds `u = −r y` along the
/// free stream: it tilts no section force, but the circulation follows
/// the faster wing, an antisymmetric twist `−α r̂ η`, and the induced drag
/// of that load against the symmetric one yaws the wing
/// ([`lifting_line_yawing_moment`], its cross term). With
/// `α = CL/(π AR A1)` the moment is quadratic in `CL`. For the elliptic
/// wing it is `−3 (AR + 2)/(8 π AR (AR + 4))`.
///
/// Source: Etkin and Reid, *Dynamics of Flight*, 3rd ed., chapter 5 (the
/// wing's `Cn_r` from the drag of the yawing wing); Anderson,
/// *Fundamentals of Aerodynamics*, 6th ed., chapter 5 (the Fourier
/// lifting line and its induced drag).
pub fn lifting_line_yaw_damping(chord: impl Fn(f64) -> f64, ar: f64, n_terms: usize) -> f64 {
    let a = lifting_line_coefficients(&chord, ar, |_| 1.0, n_terms);
    let alpha_per_cl = 1.0 / (PI * ar * a[0]);
    // Bilinear: the central difference in the yaw rate is exact.
    let plus = lifting_line_yawing_moment(&chord, ar, |eta| 1.0 - eta, n_terms);
    let minus = lifting_line_yawing_moment(&chord, ar, |eta| 1.0 + eta, n_terms);
    (plus - minus) / 2.0 * alpha_per_cl * alpha_per_cl
}

/// Lift and rolling moment coefficients `(CL, Cl)` (`Cl` right wing
/// down positive) of an untwisted wing of aspect ratio `ar` and chord
/// shape `chord(|η|)` (`a0 = 2π`) at height `h_over_b` spans above the
/// ground, whose sections sit at angle of attack `twist(η)` radians: a
/// discrete lifting line of `n` horseshoes (edges at `y = −cos(π k/n)/2`,
/// `b = 1`) whose trailing legs and their ground images (opposite
/// circulation, `2h` below) set the downwash at each horseshoe's middle,
/// `Γ_i = (a0 c_i/2)(α_i − w_i)`. Far from the ground it is Prandtl's
/// lifting line ([`lifting_line_load`], [`lifting_line_rolling_moment`]).
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., chapter 8
/// (the discrete lifting line) and section 10.4 (ground effect by
/// images); Wieselsberger's image wing (McCormick, *Aerodynamics,
/// Aeronautics and Flight Mechanics*, 2nd ed., chapter 9).
pub fn ground_lifting_line(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> (f64, f64) {
    let (cl, roll, _) = ground_lifting_line_loads(chord, ar, h_over_b, twist, n);
    (cl, roll)
}

/// [`ground_lifting_line`] with the induced drag: `(CL, Cl, CDi)`, the
/// drag `ρ Γ w` of each horseshoe with the downwash `w` of the trailing
/// legs and their images at its middle (`CDi = 2 Σ Γ w Δy / S`; in free
/// air `CL²/(π AR e)`).
///
/// Source: as [`ground_lifting_line`]; the induced drag of the discrete
/// lifting line, Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed.,
/// chapter 8.
pub fn ground_lifting_line_loads(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> (f64, f64, f64) {
    let (cl, roll, cdi, _, _) = image_lifting_line(chord, ar, h_over_b, -1.0, twist, n);
    (cl, roll, cdi)
}

/// [`ground_lifting_line`] at depth `h_over_b` spans below a
/// constant-pressure plane (a free surface at infinite Froude number):
/// the trailing legs' images carry the same circulation (AVL's
/// `IZsym = −1`), so they add downwash: `(CL, Cl, CDi)`. Far from the
/// surface it is Prandtl's lifting line.
///
/// Source: as [`ground_lifting_line`]; the same-sign image of a
/// constant-pressure boundary, Newman, *Marine Hydrodynamics*, section
/// 6.18.
pub fn free_surface_lifting_line_loads(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> (f64, f64, f64) {
    let (cl, roll, cdi, _, _) = image_lifting_line(chord, ar, h_over_b, 1.0, twist, n);
    (cl, roll, cdi)
}

/// The span load of the image lifting lines ([`ground_lifting_line_loads`]
/// for `sign = −1`, [`free_surface_lifting_line_loads`] for `+1`): each
/// horseshoe's middle `η = 2y/b` and its circulation `Γ` per unit `V b`.
///
/// Source: as [`ground_lifting_line`].
pub fn image_lifting_line_span_load(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    sign: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> Vec<(f64, f64)> {
    image_lifting_line(chord, ar, h_over_b, sign, twist, n).3
}

/// The induced yawing moment `Cn` (standard axes, nose right positive)
/// of the image lifting lines ([`ground_lifting_line_loads`] for
/// `sign = −1`, [`free_surface_lifting_line_loads`] for `+1`): each
/// horseshoe's induced drag `ρ Γ w` (the downwash of the trailing legs
/// and their images at its middle) times its arm `y`,
/// `Cn = 2 Σ Γ w y Δy / (S b)`. Only a load with an antisymmetric part
/// yaws the wing; far from the plane it is [`lifting_line_yawing_moment`].
///
/// Source: as [`ground_lifting_line`]; the yawing moment of the induced
/// drag, Etkin and Reid, *Dynamics of Flight*, 3rd ed., chapter 5.
pub fn image_lifting_line_yawing_moment(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    sign: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> f64 {
    image_lifting_line(chord, ar, h_over_b, sign, twist, n).4
}

/// The discrete image lifting line of [`ground_lifting_line_loads`] with
/// image circulation factor `sign` (−1 solid wall, +1 constant pressure):
/// `(CL, Cl, CDi, [(η, Γ)], Cn)`.
fn image_lifting_line(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    h_over_b: f64,
    sign: f64,
    twist: impl Fn(f64) -> f64,
    n: usize,
) -> (f64, f64, f64, Vec<(f64, f64)>, f64) {
    // Chord scaled to mean 1/AR (b = 1, S = 1/AR), as in the Fourier
    // solver.
    let m = 4000u32;
    let hm = PI / 2.0 / f64::from(m);
    let mean: f64 = (0..m)
        .map(|k| {
            let t = (f64::from(k) + 0.5) * hm;
            chord(t.sin()) * t.cos() * hm
        })
        .sum();
    let edges: Vec<f64> = (0..=n)
        .map(|k| -(PI * k as f64 / n as f64).cos() / 2.0)
        .collect();
    let mids: Vec<f64> = (0..n)
        .map(|k| -(PI * (k as f64 + 0.5) / n as f64).cos() / 2.0)
        .collect();
    let d2 = 4.0 * h_over_b * h_over_b;
    let leg = |yc: f64, yl: f64| {
        let d = yc - yl;
        1.0 / d + sign * (d / (d * d + d2))
    };
    // Downwash at horseshoe i's middle per unit circulation of j.
    let kernel: Vec<Vec<f64>> = mids
        .iter()
        .map(|&yc| {
            (0..n)
                .map(|j| (leg(yc, edges[j]) - leg(yc, edges[j + 1])) / (4.0 * PI))
                .collect()
        })
        .collect();
    let a0 = 2.0 * PI;
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let yc = mids[i];
        let half = a0 * chord(2.0 * yc.abs()) / mean / ar / 2.0;
        for (cell, k) in row.iter_mut().zip(&kernel[i]) {
            *cell = half * k;
        }
        row[i] += 1.0;
        row[n] = half * twist(2.0 * yc);
    }
    let gamma = solve_dense(a);
    let s = 1.0 / ar;
    let (mut cl, mut roll, mut cdi, mut yaw) = (0.0, 0.0, 0.0, 0.0);
    for (k, g) in gamma.iter().enumerate() {
        let dy = edges[k + 1] - edges[k];
        let w: f64 = kernel[k].iter().zip(&gamma).map(|(kk, gj)| kk * gj).sum();
        cl += 2.0 * g * dy / s;
        roll -= 2.0 * g * mids[k] * dy / s;
        cdi += 2.0 * g * w * dy / s;
        yaw += 2.0 * g * w * mids[k] * dy / s;
    }
    let load = mids.iter().map(|&m| 2.0 * m).zip(gamma).collect();
    (cl, roll, cdi, load, yaw)
}

/// Downwash angle per radian of angle of attack, `dε/dα`, at the point
/// `(x, y, z)` (in units of the span `b`, origin at the root quarter
/// chord, x aft, y right, z up) behind an untwisted wing of aspect ratio
/// `ar` and chord shape `chord(|η|)`, from Prandtl's lifting line: the
/// load `Γ = 2 b V Σ A_n sin nθ` is cut into `m` horseshoe vortices
/// (bound leg on the quarter-chord line, trailing legs straight aft in the
/// wing plane, as AVL's wake) and their Biot-Savart velocities summed.
/// Far behind the wing on its centre line this tends to `2 CL_α/(π AR)`
/// for the elliptic wing.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., chapter 2
/// (Biot-Savart law of straight vortex segments) and chapter 8; Etkin and
/// Reid, *Dynamics of Flight*, 3rd ed., chapter 2 (downwash at the tail).
pub fn lifting_line_downwash(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    point: [f64; 3],
    n_terms: usize,
    m: usize,
) -> f64 {
    let a = lifting_line_coefficients(chord, ar, |_| 1.0, n_terms);
    let gamma = |th: f64| -> f64 {
        2.0 * a
            .iter()
            .enumerate()
            .map(|(k, an)| an * ((k + 1) as f64 * th).sin())
            .sum::<f64>()
    };
    let mut w = 0.0;
    for k in 0..m {
        let (t0, t1) = (k as f64 * PI / m as f64, (k + 1) as f64 * PI / m as f64);
        let g = gamma(0.5 * (t0 + t1));
        let ya = -0.5 * t0.cos();
        let yb = -0.5 * t1.cos();
        let pa = [point[0], point[1] - ya, point[2]];
        let pb = [point[0], point[1] - yb, point[2]];
        w += g * (bound_segment_w(pa, pb) + trailing_leg_w(pb) - trailing_leg_w(pa));
    }
    -w
}

/// Upward velocity (z, up positive) per unit circulation at `point` of a
/// horseshoe vortex whose bound leg runs from `a` to `b` (a straight
/// segment, `a` left of `b` for positive lift with x aft) and whose
/// trailing legs run from `b` and `a` straight aft to `x = +∞`, as AVL's
/// wake. Ahead of a lifting horseshoe it is upwash; far behind its middle
/// it tends to the downwash `−2/(π |b − a|)` of two infinite lines.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 2.11 and 10.4 (Biot-Savart law of straight vortex segments, the
/// horseshoe element).
pub fn horseshoe_upwash(a: [f64; 3], b: [f64; 3], point: [f64; 3]) -> f64 {
    let ra = [point[0] - a[0], point[1] - a[1], point[2] - a[2]];
    let rb = [point[0] - b[0], point[1] - b[1], point[2] - b[2]];
    bound_segment_w(ra, rb) + trailing_leg_w(rb) - trailing_leg_w(ra)
}

/// z velocity per unit circulation at `r1 = P − A`, `r2 = P − B` of the
/// straight vortex segment from `A` to `B`.
fn bound_segment_w(r1: [f64; 3], r2: [f64; 3]) -> f64 {
    let cross = [
        r1[1] * r2[2] - r1[2] * r2[1],
        r1[2] * r2[0] - r1[0] * r2[2],
        r1[0] * r2[1] - r1[1] * r2[0],
    ];
    let c2 = cross.iter().map(|c| c * c).sum::<f64>();
    let n1 = r1.iter().map(|c| c * c).sum::<f64>().sqrt();
    let n2 = r2.iter().map(|c| c * c).sum::<f64>().sqrt();
    let r0 = [r1[0] - r2[0], r1[1] - r2[1], r1[2] - r2[2]];
    let dot = (0..3)
        .map(|i| r0[i] * (r1[i] / n1 - r2[i] / n2))
        .sum::<f64>();
    cross[2] / c2 * dot / (4.0 * PI)
}

/// z velocity per unit circulation at `r = P − A` of the semi-infinite
/// vortex from `A` running to `x = +∞`.
fn trailing_leg_w(r: [f64; 3]) -> f64 {
    // e × r with e = x: (0, −r_z, r_y); |r × e|² = r_y² + r_z².
    let n = r.iter().map(|c| c * c).sum::<f64>().sqrt();
    r[1] / (r[1] * r[1] + r[2] * r[2]) * (1.0 + r[0] / n) / (4.0 * PI)
}

/// Prandtl's biplane interference factor `σ` of two equal elliptically
/// loaded wings of span `b` at vertical gap `g` (no stagger, `gap_over_span
/// = g/b > 0`): the mutual induced drag over each wing's own, so the pair
/// with lift `L` split equally has `D_i = L² (1 + σ) / (2 π q b²)`.
/// Computed in the Trefftz plane: the far-wake downwash of one wing
/// ([`lifting_line_downwash`] far behind) at the other's span, weighted by
/// its elliptic load, over the wing's own far downwash `2 A_1`.
///
/// Source: Prandtl, "Induced drag of multiplanes", NACA TN 182, 1924;
/// Munk, NACA Report 121 (the stagger theorem: σ does not depend on
/// stagger). Millikan's fit `σ ≈ (1 − 0.66 g/b)/(1.055 + 3.7 g/b)` is
/// [`biplane_sigma_fit`].
pub fn biplane_sigma(gap_over_span: f64) -> f64 {
    let ell = |e: f64| (1.0 - e * e).max(0.0).sqrt();
    let ar = 6.0; // σ of elliptic loads does not depend on the wings' AR.
    let own = lifting_line_downwash(ell, ar, [1e4, 0.0, 0.0], 20, 2001);
    let n = 200u32;
    let h = PI / f64::from(n);
    let mutual: f64 = (0..n)
        .map(|k| {
            let th = (f64::from(k) + 0.5) * h;
            let p = [1e4, -0.5 * th.cos(), gap_over_span];
            th.sin().powi(2) * lifting_line_downwash(ell, ar, p, 20, 2001) * h
        })
        .sum();
    mutual / (own * PI / 2.0)
}

/// Millikan's fit to Prandtl's biplane factor, `σ ≈ (1 − 0.66 g/b) /
/// (1.055 + 3.7 g/b)` (see [`biplane_sigma`]).
///
/// Source: Millikan, *Aerodynamics of the Airplane*, 1941, chapter 4.
pub fn biplane_sigma_fit(gap_over_span: f64) -> f64 {
    (1.0 - 0.66 * gap_over_span) / (1.055 + 3.7 * gap_over_span)
}

/// Upwash angle per unit lift coefficient, `Δα/CL = (π/48) S/H²`, at a
/// small wing of area `S` midway between the floor and ceiling of a
/// closed channel of height `H` (no side walls; `s_over_h2 = S/H²`). The
/// solid walls reflect the wing's horseshoe into images at heights `nH`
/// with circulation `(−1)^n Γ`; their trailing legs (semi-infinite at
/// the wing) give `w/V = −Γ b Σ (−1)^n/(n² H²) / (4π V)` per image pair
/// row, and `Σ_(n≥1) (−1)^n/n² = −π²/12`. Glauert's form `Δα = δ (S/C) CL`
/// with the boundary factor folded in.
///
/// Source: Glauert, "Wind tunnel interference on wings, bodies and
/// airscrews", ARC R&M 1566, 1933; Barlow, Rae and Pope, *Low-Speed Wind
/// Tunnel Testing*, 3rd ed., chapter 10 (the method of images).
pub fn channel_wall_upwash(s_over_h2: f64) -> f64 {
    PI / 48.0 * s_over_h2
}

/// Glauert's boundary-correction factor `δ` of a closed rectangular
/// tunnel of `width` B and `height` H for a small wing at its centre:
/// `Δα = δ (S/C) CL` with `C = B H`. The walls reflect the wing's
/// horseshoe into images at `(jB, kH)` with circulation `(−1)^k Γ`; the
/// semi-infinite trailing legs give, per image, half the upwash of a 2D
/// vortex pair, and the sum over k has a closed form for each column:
/// `Σ_k (−1)^k (a² − k²H²)/(a² + k²H²)² = (π/H)² cosh(πa/H)/sinh²(πa/H)`,
/// so
///
/// ```text
/// δ = (B H / 8π) [π²/(6H²) + 2 Σ_(j≥1) (π/H)² cosh(πjB/H)/sinh²(πjB/H)]
/// ```
///
/// (0.1368 for a square tunnel; `πB/(48H)` as the side walls go away,
/// [`channel_wall_upwash`]).
///
/// Source: Glauert, "Wind tunnel interference on wings, bodies and
/// airscrews", ARC R&M 1566, 1933; Barlow, Rae and Pope, *Low-Speed Wind
/// Tunnel Testing*, 3rd ed., section 10.3 (δ = 0.137 for a small wing in
/// a closed square tunnel).
pub fn rect_tunnel_delta(width: f64, height: f64) -> f64 {
    let k = PI / height;
    let mut sum = PI * PI / (6.0 * height * height);
    for j in 1..=60 {
        let a = k * f64::from(j) * width;
        if a > 700.0 {
            break;
        }
        sum += 2.0 * k * k * a.cosh() / (a.sinh() * a.sinh());
    }
    width * height / (8.0 * PI) * sum
}

/// Slender-body velocity at `p` induced by a body whose axis and radius
/// are given at stations `axis = [x, z, R]` (x increasing, y = 0), taken
/// piecewise linear between them. Returns `[w, u]`: the upwash per unit
/// crossflow speed (free stream `U sin α` along z) and the axial
/// velocity per unit axial speed (`U cos α` along x).
///
/// The body is a line of 3D dipoles of density `−2π R(x)²` along z (the
/// crossflow around each circular section) and of sources of density
/// `dS/dx` with `S = π R²` (the displacement), integrated with `steps`
/// midpoint steps. Close to the body the dipoles give the 2D cylinder
/// field `R² (y² − Δz²)/r⁴`; far away a point dipole of moment `2 Vol`.
///
/// Source: Munk, "The aerodynamic forces on airship hulls", NACA Report
/// 184, 1924; Ashley and Landahl, *Aerodynamics of Wings and Bodies*,
/// chapter 6 (slender-body theory); Katz and Plotkin, *Low-Speed
/// Aerodynamics*, 2nd ed., section 3.5 (3D doublet).
pub fn slender_body_velocity(axis: &[[f64; 3]], p: [f64; 3], steps: u32) -> [f64; 2] {
    let at = |x: f64| {
        let k = axis
            .windows(2)
            .position(|w| w[1][0] >= x)
            .unwrap_or(axis.len() - 2);
        let (a, b) = (axis[k], axis[k + 1]);
        let t = (x - a[0]) / (b[0] - a[0]);
        (a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]))
    };
    let (x0, x1) = (axis[0][0], axis[axis.len() - 1][0]);
    let h = (x1 - x0) / f64::from(steps);
    let (mut w, mut u) = (0.0, 0.0);
    for k in 0..steps {
        let xm = x0 + (f64::from(k) + 0.5) * h;
        let (zm, rm) = at(xm);
        let (_, ra) = at(xm - 0.5 * h);
        let (_, rb) = at(xm + 0.5 * h);
        let d = [p[0] - xm, p[1], p[2] - zm];
        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let r3 = r2 * r2.sqrt();
        let m = -2.0 * PI * rm * rm * h;
        w += m * (3.0 * d[2] * d[2] / r2 - 1.0) / (4.0 * PI * r3);
        u += PI * (rb * rb - ra * ra) * d[0] / (4.0 * PI * r3);
    }
    [w, u]
}

/// Span efficiency `e = L² / (π q b² D_i)` of the optimally loaded
/// lifting system whose Trefftz-plane trace is made of the polylines
/// `traces` (each a list of points `(y, z)` running left to right, the
/// lifting side's normal on the left of the direction of travel, i.e. up
/// for a flat wing; span `b` = the y extent of all points), by Munk's
/// criterion: the circulation that minimises the induced drag at fixed
/// lift. Each polyline segment is cut into equal panels of constant
/// circulation, about `panel` long (segment lengths should be multiples
/// of it: unequal panels at a corner spoil the scheme); the trailing
/// vortices at the panel ends are 2-D point vortices; normalwash at panel
/// centres. The error is first order in the panel size (a flat trace of
/// `n` panels gives `1 + 1/n`), so callers extrapolate from `panel` and
/// `panel/2`.
///
/// Source: Munk, "The minimum induced drag of aerofoils", NACA Report 121,
/// 1921; Kroo, "Drag due to lift: concepts for prediction and reduction",
/// Annual Review of Fluid Mechanics 33, 2001 (nonplanar optimum, discrete
/// Trefftz-plane method).
pub fn trefftz_optimum_efficiency(traces: &[&[(f64, f64)]], panel: f64) -> f64 {
    // Panels as (start, end) points.
    let mut panels: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for trace in traces {
        for w in trace.windows(2) {
            let at = |t: f64| {
                (
                    w[0].0 + t * (w[1].0 - w[0].0),
                    w[0].1 + t * (w[1].1 - w[0].1),
                )
            };
            let n_per_segment = ((w[1].0 - w[0].0).hypot(w[1].1 - w[0].1) / panel)
                .round()
                .max(1.0) as usize;
            for k in 0..n_per_segment {
                let (t0, t1) = (
                    k as f64 / n_per_segment as f64,
                    (k + 1) as f64 / n_per_segment as f64,
                );
                panels.push((at(t0), at(t1)));
            }
        }
    }
    let n = panels.len();
    let dy: Vec<f64> = panels.iter().map(|(p, q)| q.0 - p.0).collect();
    let dz: Vec<f64> = panels.iter().map(|(p, q)| q.1 - p.1).collect();
    let len: Vec<f64> = (0..n).map(|i| dy[i].hypot(dz[i])).collect();
    // Normalwash at panel i per unit circulation on panel j: panel j's
    // trailing vortices are +Γ at its first point and −Γ at its second.
    let wn = |i: usize, j: usize| -> f64 {
        let (p, q) = panels[i];
        let (yc, zc) = (0.5 * (p.0 + q.0), 0.5 * (p.1 + q.1));
        // Normal on the left of travel: (−dz, dy)/len.
        let (ny, nz) = (-dz[i] / len[i], dy[i] / len[i]);
        let mut w = 0.0;
        for (node, sign) in [(panels[j].0, 1.0), (panels[j].1, -1.0)] {
            let (ry, rz) = (yc - node.0, zc - node.1);
            let r2 = ry * ry + rz * rz;
            // Point vortex of strength g, positive clockwise seen from
            // behind (the left-end vortex of a lifting panel): v = g rz/(2π
            // r²), w = −g ry/(2π r²), downwash between the two ends.
            w += sign * (rz * ny - ry * nz) / (2.0 * PI * r2);
        }
        w
    };
    // ρ = V = 1: L = Σ Γ dy, D = −½ Σ Γ_i wn_i len_i = ½ Γᵀ A Γ with A
    // the symmetrised matrix below.
    let mut a = vec![vec![0.0; n + 1]; n];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = -0.5 * (wn(i, j) * len[i] + wn(j, i) * len[j]);
        }
        a[i][n] = dy[i];
    }
    // Lagrange: A Γ = λ dy; with λ = 1, D = ½ Γᵀ A Γ = ½ L.
    let g = solve_dense(a);
    let lift: f64 = g.iter().zip(&dy).map(|(gi, d)| gi * d).sum();
    let drag = 0.5 * lift;
    let ys = traces.iter().flat_map(|t| t.iter().map(|p| p.0));
    let (lo, hi) = ys.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
    let b = hi - lo;
    // e = L² / (π q b² D), q = ½.
    lift * lift / (PI * 0.5 * b * b * drag)
}

/// Slender-body wing-body interference factor `K_W(B)`: lift of the wing
/// panels in the presence of a circular body of radius `r` over the lift
/// of the exposed panels joined together, `τ = r/s` (`s` the semispan
/// including the body). With `K_B(W) = (1 + τ)² − K_W(B)` (the body's
/// share), the wing-body lift is `(1 + τ)²` times the joined panels'.
///
/// Source: Pitts, Nielsen and Kaattari, "Lift and center of pressure of
/// wing-body-tail combinations at subsonic, transonic, and supersonic
/// speeds", NACA Report 1307, 1957.
pub fn wing_body_kw(tau: f64) -> f64 {
    let t = tau;
    2.0 / PI
        * ((1.0 + t.powi(4)) * (0.5 * (0.5 * (1.0 / t - t)).atan() + PI / 4.0)
            - t * t * ((1.0 / t - t) + 2.0 * t.atan()))
        / (1.0 - t).powi(2)
}

/// Lamb's apparent-mass factors `(k1, k2)` of a prolate spheroid of
/// fineness ratio `f` = length/diameter > 1 (axial and transverse), from
/// `e = √(1 − 1/f²)`, `L = ln((1 + e)/(1 − e))`,
/// `α0 = 2(1 − e²)/e³ (L/2 − e)`, `β0 = 1/e² − (1 − e²) L/(2 e³)`,
/// `k1 = α0/(2 − α0)`, `k2 = β0/(2 − β0)`. Munk's moment on the spheroid at
/// angle of attack α in potential flow is `q Vol (k2 − k1) sin 2α`;
/// slender-body theory takes `k2 − k1 = 1`.
///
/// Source: Lamb, *Hydrodynamics*, 6th ed., §373; Munk, "The aerodynamic
/// forces on airship hulls", NACA Report 184, 1924.
pub fn spheroid_apparent_mass(f: f64) -> (f64, f64) {
    let e = (1.0 - 1.0 / (f * f)).sqrt();
    let l = ((1.0 + e) / (1.0 - e)).ln();
    let a0 = 2.0 * (1.0 - e * e) / e.powi(3) * (0.5 * l - e);
    let b0 = 1.0 / (e * e) - (1.0 - e * e) * l / (2.0 * e.powi(3));
    (a0 / (2.0 - a0), b0 / (2.0 - b0))
}

/// Effective aspect ratio factor `AR_e/AR = 1 + 1.9 h/b` of a wing of
/// span `b` with end plates of height `h` on both tips (small plates,
/// `h/b` up to about 0.3).
///
/// Source: Hoerner and Borst, *Fluid-Dynamic Lift*, 1975, chapter 3 (end
/// plates); Raymer, *Aircraft Design: A Conceptual Approach*, chapter 12.
pub fn end_plate_factor(h_over_b: f64) -> f64 {
    1.0 + 1.9 * h_over_b
}

/// Lift slope `CL_α` (per radian) of an untwisted wing of aspect ratio `ar`
/// and chord shape `chord(|η|)` with `a0 = 2π` sections, from Prandtl's
/// lifting-line theory: `CL = π AR A1` for a unit angle of attack, solved
/// as in [`lifting_line_rolling_moment`].
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (the general lifting-line solution).
pub fn lifting_line_lift_slope(chord: impl Fn(f64) -> f64, ar: f64, n_terms: usize) -> f64 {
    let a = lifting_line_coefficients(chord, ar, |_| 1.0, n_terms);
    PI * ar * a[0]
}

/// Span efficiency `e = CL² / (π AR CDi) = A1² / Σ n A_n²` of an untwisted
/// wing of aspect ratio `ar` and chord shape `chord(|η|)`, from Prandtl's
/// lifting-line theory (1 for the elliptic chord).
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (induced drag of the general lifting line, `δ = Σ n (A_n/A1)²` - 1).
pub fn lifting_line_span_efficiency(chord: impl Fn(f64) -> f64, ar: f64, n_terms: usize) -> f64 {
    let a = lifting_line_coefficients(chord, ar, |_| 1.0, n_terms);
    let sum: f64 = a
        .iter()
        .zip(1u32..)
        .map(|(an, n)| f64::from(n) * an * an)
        .sum();
    a[0] * a[0] / sum
}

/// Lift coefficient and span efficiency `(CL, e)` of a wing of aspect
/// ratio `ar` and chord shape `chord(|η|)` whose sections sit at angle of
/// attack `twist(η)` radians (`a0 = 2π`), from Prandtl's lifting line:
/// `CL = π AR A1`, `e = A1² / Σ n A_n²`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5.
pub fn lifting_line_load(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
) -> (f64, f64) {
    let a = lifting_line_coefficients(chord, ar, twist, n_terms);
    let sum: f64 = a
        .iter()
        .zip(1u32..)
        .map(|(an, n)| f64::from(n) * an * an)
        .sum();
    (PI * ar * a[0], a[0] * a[0] / sum)
}

/// The section angle of attack (radians) at `η` that gives a wing of
/// aspect ratio `ar` and chord shape `chord(|η|)` an elliptic lift
/// distribution with lift coefficient `cl` in lifting-line theory
/// (`a0 = 2π`): with only `A1 = CL / (π AR)`, the monoplane equation gives
/// `α = A1 (1 + 4 b √(1 − η²) / (a0 c(η)))`. At the tips it is `A1`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 5
/// (the monoplane equation); Phillips, *Mechanics of Flight*, 2nd ed.,
/// chapter 1 (washout for minimum induced drag).
pub fn elliptic_load_twist(chord: impl Fn(f64) -> f64, ar: f64, cl: f64, eta: f64) -> f64 {
    // b = 1 and S = 1/AR: the chord scaled to mean 1/AR, as in the solver.
    let m = 4000u32;
    let h = PI / 2.0 / f64::from(m);
    let mean: f64 = (0..m)
        .map(|k| {
            let t = (f64::from(k) + 0.5) * h;
            chord(t.sin()) * t.cos() * h
        })
        .sum();
    let c = chord(eta.abs()) / mean / ar;
    let a1 = cl / (PI * ar);
    a1 * (1.0 + 4.0 * (1.0 - eta * eta).max(0.0).sqrt() / (2.0 * PI * c))
}

/// Thin-airfoil zero-lift angle and quarter-chord moment `(α_L0, cm_c/4)`
/// (radians, per unit chord) of a camber line with slope `dzdx(x)`,
/// `0 <= x <= 1`: `α_L0 = −(1/π) ∫ dz/dx (cos θ − 1) dθ`,
/// `cm_c/4 = (π/4)(A2 − A1)`, `A_n = (2/π) ∫ dz/dx cos nθ dθ`,
/// `x = (1 − cos θ)/2`, by the midpoint rule with `n` panels in `θ`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 4
/// (the cambered airfoil).
pub fn thin_airfoil(dzdx: impl Fn(f64) -> f64, n: u32) -> (f64, f64) {
    let h = PI / f64::from(n);
    let (mut al0, mut a1, mut a2) = (0.0, 0.0, 0.0);
    for k in 0..n {
        let th = (f64::from(k) + 0.5) * h;
        let s = dzdx(0.5 * (1.0 - th.cos())) * h;
        al0 -= s * (th.cos() - 1.0) / PI;
        a1 += 2.0 / PI * s * th.cos();
        a2 += 2.0 / PI * s * (2.0 * th).cos();
    }
    (al0, PI / 4.0 * (a2 - a1))
}

/// Thin-airfoil hinge moments of a plain flap hinged at chord fraction
/// `x_hinge`, per radian of angle of attack and of flap deflection
/// (trailing edge down positive): `(h_α, h_δ)`, the moment of the load on
/// the flap about the hinge over `q c²`, positive for an upward load
/// (it pushes the trailing edge up). Glauert's load
/// `ΔCp = 4 A0 cot(θ/2) + (4δ/π) ln|sin((θ + θ_h)/2) / sin((θ − θ_h)/2)|`,
/// `A0 = α + δ (π − θ_h)/π`, `x = (1 − cos θ)/2`, is integrated by the
/// midpoint rule with `n` panels in `θ` from the hinge to the trailing
/// edge (the logarithm is integrable).
///
/// Source: H. Glauert, "Theoretical relationships for an aerofoil with
/// hinged flap", ARC R&M 1095, 1927; Abbott and von Doenhoff, *Theory of
/// Wing Sections*, sec. 8.5 (the flapped thin airfoil).
pub fn thin_airfoil_hinge_moments(x_hinge: f64, n: u32) -> (f64, f64) {
    let th_h = (1.0 - 2.0 * x_hinge).acos();
    let h = (PI - th_h) / f64::from(n);
    let (mut h_alpha, mut h_delta) = (0.0, 0.0);
    for k in 0..n {
        let th = th_h + (f64::from(k) + 0.5) * h;
        // (x − x_h) dx with x = (1 − cos θ)/2.
        let w = (th_h.cos() - th.cos()) / 2.0 * th.sin() / 2.0 * h;
        let cot = (1.0 + th.cos()) / th.sin();
        let log = (((th + th_h) / 2.0).sin() / ((th - th_h) / 2.0).sin())
            .abs()
            .ln();
        h_alpha += 4.0 * cot * w;
        h_delta += (4.0 * (PI - th_h) / PI * cot + 4.0 / PI * log) * w;
    }
    (h_alpha, h_delta)
}

/// Thin-airfoil plain-flap effectiveness `dα_L0/dδ` of a flap hinged at
/// chord fraction `x_hinge`: `−(π − θ_f + sin θ_f)/π`, `cos θ_f = 1 − 2 x_hinge`.
///
/// Source: Anderson, *Fundamentals of Aerodynamics*, 6th ed., chapter 4
/// (flap effectiveness); the same as [`thin_airfoil`] of a slope step.
pub fn flap_effectiveness(x_hinge: f64) -> f64 {
    let th = (1.0 - 2.0 * x_hinge).acos();
    -(PI - th + th.sin()) / PI
}

/// Camber-line slope of the NACA 4-digit section with maximum camber `m`
/// (fraction of chord) at `p` (fraction of chord), at `x`.
///
/// Source: Abbott and von Doenhoff, *Theory of Wing Sections*, section 6.4.
pub fn naca4_camber_slope(m: f64, p: f64, x: f64) -> f64 {
    if x < p {
        2.0 * m / (p * p) * (p - x)
    } else {
        2.0 * m / ((1.0 - p) * (1.0 - p)) * (p - x)
    }
}

/// The Fourier coefficients `A_1..A_n` of `Γ = 2 b V Σ A_n sin nθ` for a
/// wing of aspect ratio `ar`, chord shape `chord(|η|)` and section angle of
/// attack `twist(η)` (radians), `η = −cos θ`, with `a0 = 2π`, by
/// collocation at `n_terms` equally spaced `θ`.
fn lifting_line_coefficients(
    chord: impl Fn(f64) -> f64,
    ar: f64,
    twist: impl Fn(f64) -> f64,
    n_terms: usize,
) -> Vec<f64> {
    // Scale the chord so the wing has b = 1 and S = 1/AR: mean chord 1/AR.
    // Mean chord by the midpoint rule in eta = sin t, smooth at the tip
    // even where the chord has a square-root edge.
    let m = 4000u32;
    let h = PI / 2.0 / f64::from(m);
    let mean: f64 = (0..m)
        .map(|k| {
            let t = (f64::from(k) + 0.5) * h;
            chord(t.sin()) * t.cos() * h
        })
        .sum();
    let c = |eta: f64| chord(eta) / mean / ar;
    let a0 = 2.0 * PI;
    let n = n_terms;
    let mut a = vec![vec![0.0; n + 1]; n];
    for (k, row) in a.iter_mut().enumerate() {
        let th = (k + 1) as f64 * PI / (n + 1) as f64;
        let eta = -th.cos();
        let mu = c(eta.abs()) * a0 / 4.0;
        for (j, cell) in row.iter_mut().take(n).enumerate() {
            let nn = (j + 1) as f64;
            *cell = (nn * th).sin() * (th.sin() + nn * mu);
        }
        row[n] = mu * twist(eta) * th.sin();
    }
    solve_dense(a)
}

/// Lift and quarter-chord moment slopes `(cl_α, cm_α)` per radian of a
/// two-dimensional flat plate of chord 1 parallel to the ground at height
/// `h_over_c`, in linear theory: `n` equal panels, each with a lumped
/// vortex at its quarter point and a flow-tangency point at its three
/// quarter point (exact `2π` and `0` in free air for any `n`), and the
/// ground as image vortices of opposite sign at depth `2h` below. The
/// load is `cl = 2 ΣΓ/(V c)` and `cm_c/4 = −2 ΣΓ (x − c/4)/(V c²)`.
/// The third value is the second-order lift `cl_αα` (`cl ≈ cl_α α +
/// cl_αα α²`): Kutta-Joukowski with the local speed `V + u`, where the
/// images slow the flow at each bound vortex, `cl_αα = 2 Σ Γ_i u_i`
/// (per unit α and V); it tends to `−cl_α²/(8π h/c)` far from the ground
/// (one image vortex at depth 2h).
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 (lumped vortex element) and 11.1 (discrete vortex method), with the
/// ground image of section 5.6 (the plate in ground effect).
pub fn ground_flat_plate_2d(h_over_c: f64, n: usize) -> (f64, f64, f64) {
    image_flat_plate_2d(h_over_c, n, -1.0)
}

/// Second-order lift and quarter-chord moment `(cl_αα, cm_αα)` of the
/// 2D flat plate over the ground of [`ground_flat_plate_2d`]
/// (`cl ≈ cl_α α + cl_αα α²`, `cm ≈ cm_α α + cm_αα α²`): Kutta-Joukowski
/// with the local speed `V + u_i` at each bound vortex, where the image
/// vortices slow the flow, so each vortex's extra force `2 Γ_i u_i` acts
/// at its own station: `cl_αα = 2 Σ Γ_i u_i`, `cm_αα = −2 Σ Γ_i u_i
/// (x_i − 1/4)` (per unit α and V, chord 1).
///
/// Source: as [`ground_flat_plate_2d`].
pub fn ground_flat_plate_2d_second_order(h_over_c: f64, n: usize) -> (f64, f64) {
    let dx = 1.0 / n as f64;
    let xv: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let xc = (i as f64 + 0.75) * dx;
        for (cell, &x) in row.iter_mut().zip(&xv) {
            let d = xc - x;
            *cell = (-1.0 / d + d / (d * d + 4.0 * h_over_c * h_over_c)) / (2.0 * PI);
        }
        row[n] = -1.0;
    }
    let gamma = solve_dense(a);
    let h2 = 2.0 * h_over_c;
    let (mut claa, mut cmaa) = (0.0, 0.0);
    for (gi, xi) in gamma.iter().zip(&xv) {
        let u: f64 = gamma
            .iter()
            .zip(&xv)
            .map(|(gj, xj)| -gj * h2 / (2.0 * PI * ((xi - xj).powi(2) + h2 * h2)))
            .sum();
        claa += 2.0 * gi * u;
        cmaa -= 2.0 * gi * u * (xi - 0.25);
    }
    (claa, cmaa)
}

/// Lift coefficient of each of several 2D lumped-vortex flat plates of
/// chord 1 at a finite incidence, solved together: `plates = [(x, z, θ)]`
/// gives each leading edge and incidence (radians, nose up), the stream
/// has unit speed along +x, and `image = Some((z, sign))` adds the mirror
/// of every vortex at `2z − z_vortex` with `sign` times its circulation
/// (−1 a rigid ground, +1 a free surface). Exact at the given angles:
/// the panels stay on the chord line (as AVL keeps its geometry) and
/// only the normal turns, `n = (sin θ, cos θ)`, so the tangency
/// condition picks up the induced streamwise velocity, `u sin θ + w cos
/// θ = −sin θ`; each bound vortex then gets Kutta-Joukowski's lift with
/// its local streamwise speed, `cl = 2 Σ Γ_i (1 + u_i)` (its own
/// velocity left out). Both terms make lift quadratic in θ wherever
/// other plates or images induce `u`.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4, 11.1 (lumped vortices, several lifting elements) and 12.3 (the
/// local-velocity force); images as in section 5.6.
pub fn plates_incidence_2d(
    plates: &[(f64, f64, f64)],
    image: Option<(f64, f64)>,
    n: usize,
) -> Vec<f64> {
    let dx = 1.0 / n as f64;
    let m = plates.len() * n;
    let xv: Vec<(f64, f64)> = plates
        .iter()
        .flat_map(|&(x0, z0, _)| (0..n).map(move |j| (x0 + (j as f64 + 0.25) * dx, z0)))
        .collect();
    // (u, w) at p of a unit vortex at v, plus its image.
    let vel = |p: (f64, f64), v: (f64, f64)| {
        let one = |(x0, z0): (f64, f64), s: f64| {
            let (a, b) = (p.0 - x0, p.1 - z0);
            let r2 = 2.0 * PI * (a * a + b * b);
            (s * b / r2, -s * a / r2)
        };
        let (mut u, mut w) = one(v, 1.0);
        if let Some((h, sign)) = image {
            let (ui, wi) = one((v.0, 2.0 * h - v.1), sign);
            u += ui;
            w += wi;
        }
        (u, w)
    };
    let mut a = vec![vec![0.0; m + 1]; m];
    for (i, row) in a.iter_mut().enumerate() {
        let (x0, z0, th) = plates[i / n];
        let (s, c) = th.sin_cos();
        let cp = (x0 + ((i % n) as f64 + 0.75) * dx, z0);
        for (cell, &v) in row.iter_mut().zip(&xv) {
            let (u, w) = vel(cp, v);
            *cell = u * s + w * c;
        }
        row[m] = -s;
    }
    let gamma = solve_dense(a);
    (0..plates.len())
        .map(|p| {
            (p * n..(p + 1) * n)
                .map(|i| {
                    let u: f64 = xv
                        .iter()
                        .zip(&gamma)
                        .enumerate()
                        .map(|(j, (&v, g))| {
                            if j != i {
                                return g * vel(xv[i], v).0;
                            }
                            // A vortex induces nothing on itself; only its
                            // image counts.
                            image.map_or(0.0, |(h, sign)| {
                                g * sign / (2.0 * PI * (xv[i].1 - (2.0 * h - v.1)))
                            })
                        })
                        .sum();
                    2.0 * gamma[i] * (1.0 + u)
                })
                .sum()
        })
        .collect()
}

/// Lift coefficient of one 2D lumped-vortex plate of chord 1 on the x
/// axis whose `n` equal panels have their own normal tilts `delta`
/// (radians, nose up: panel i's normal is `(sin δ_i, cos δ_i)`, as AVL
/// turns its normals by camber slope and incidence), in a unit stream
/// at angle of attack `alpha`, with an optional image plane `image =
/// Some((z, sign))` as in [`plates_incidence_2d`]. Exact at the given
/// angles: tangency `(cos α + u) sin δ_i + (sin α + w) cos δ_i = 0` at
/// each 3/4-panel point, then Kutta-Joukowski with the local velocity
/// at each bound vortex (its own left out), resolved normal to the
/// stream: `cl = 2 Σ Γ_i ((cos α + u_i) cos α + (sin α + w_i) sin α)`.
/// With all `δ_i = θ` and α = 0 it is [`plates_incidence_2d`].
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4, 11.1 (lumped vortices on a cambered line) and 12.3; images as in
/// section 5.6.
pub fn plate_normals_2d(delta: &[f64], alpha: f64, image: Option<(f64, f64)>) -> f64 {
    let n = delta.len();
    let dx = 1.0 / n as f64;
    let xv: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    // (u, w) at (x, 0) of a unit vortex at (x0, 0), without and with
    // its image.
    let free = |x: f64, x0: f64| (0.0, -(x - x0) / (2.0 * PI * (x - x0).powi(2)));
    let mirror = |x: f64, x0: f64| {
        image.map_or((0.0, 0.0), |(h, sign)| {
            let (a, b) = (x - x0, -2.0 * h);
            let r2 = 2.0 * PI * (a * a + b * b);
            (sign * b / r2, -sign * a / r2)
        })
    };
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let (s, c) = delta[i].sin_cos();
        let xc = (i as f64 + 0.75) * dx;
        for (cell, &x0) in row.iter_mut().zip(&xv) {
            let (u0, w0) = free(xc, x0);
            let (u1, w1) = mirror(xc, x0);
            *cell = (u0 + u1) * s + (w0 + w1) * c;
        }
        row[n] = -(ca * s + sa * c);
    }
    let gamma = solve_dense(a);
    (0..n)
        .map(|i| {
            let (mut u, mut w) = (0.0, 0.0);
            for (j, (&x0, g)) in xv.iter().zip(&gamma).enumerate() {
                let (u1, w1) = mirror(xv[i], x0);
                let (u0, w0) = if j == i { (0.0, 0.0) } else { free(xv[i], x0) };
                u += g * (u0 + u1);
                w += g * (w0 + w1);
            }
            2.0 * gamma[i] * ((ca + u) * ca + (sa + w) * sa)
        })
        .sum()
}

/// Lift coefficient of a 2D lumped-vortex flat plate of chord 1 with a
/// control deflected the way AVL deflects it: AVL solves the
/// circulation of each control as a unit sensitivity on the undeflected
/// normals (`GAM_U_D`), so the tangency condition is linear in the
/// deflection, `w_i = −(sin α + g_i δ cos α)` (the normal's turn `g_i δ`
/// at panel i dotted with the stream, `g_i` its control gain, `δ` in
/// radians), with no `u δ` term; the force is still Kutta-Joukowski with
/// the local velocity at each bound vortex (its own left out), resolved
/// normal to the stream, as in [`plate_normals_2d`]. `n = gains.len()`
/// equal panels on the x axis; `image` as in [`plates_incidence_2d`].
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 and 11.1; AVL 3.52 `aero.f`/`asetup.f` (control sensitivities
/// superposed on the solution); images as in section 5.6.
pub fn plate_flap_2d(gains: &[f64], delta: f64, alpha: f64, image: Option<(f64, f64)>) -> f64 {
    let (ca, sa) = (alpha.cos(), alpha.sin());
    plate_flap_2d_loads(gains, delta, alpha, image)
        .iter()
        .map(|&(_, fx, fz)| fz * ca - fx * sa)
        .sum()
}

/// The per-vortex forces of [`plate_flap_2d`] in body axes (x aft, z
/// up): `(x_i, f_x, f_z)` for each bound vortex, `f = 2 Γ_i (−w_i, u_i)`
/// with the local velocity `(cos α + u, sin α + w)`, so that their sum
/// resolved normal to the stream is the lift coefficient. The moment of
/// these forces about a hinge at `x_h` on the chord line is
/// `−Σ g_i (x_i − x_h) f_z,i` (AVL's `CHINGE`, positive nose up about
/// the +y hinge axis, gain-weighted).
///
/// Source: as [`plate_flap_2d`]; AVL 3.52 `aero.f` SFFORC (hinge
/// moments).
pub fn plate_flap_2d_loads(
    gains: &[f64],
    delta: f64,
    alpha: f64,
    image: Option<(f64, f64)>,
) -> Vec<(f64, f64, f64)> {
    let n = gains.len();
    let dx = 1.0 / n as f64;
    let xv: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    let free = |x: f64, x0: f64| -1.0 / (2.0 * PI * (x - x0));
    let mirror = |x: f64, x0: f64| {
        image.map_or((0.0, 0.0), |(h, sign)| {
            let (a, b) = (x - x0, -2.0 * h);
            let r2 = 2.0 * PI * (a * a + b * b);
            (sign * b / r2, -sign * a / r2)
        })
    };
    let (ca, sa) = (alpha.cos(), alpha.sin());
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let xc = (i as f64 + 0.75) * dx;
        for (cell, &x0) in row.iter_mut().zip(&xv) {
            *cell = free(xc, x0) + mirror(xc, x0).1;
        }
        row[n] = -(sa + gains[i] * delta * ca);
    }
    let gamma = solve_dense(a);
    (0..n)
        .map(|i| {
            let (mut u, mut w) = (0.0, 0.0);
            for (j, (&x0, g)) in xv.iter().zip(&gamma).enumerate() {
                let (u1, w1) = mirror(xv[i], x0);
                u += g * u1;
                w += g * (w1 + if j == i { 0.0 } else { free(xv[i], x0) });
            }
            (xv[i], -2.0 * gamma[i] * (sa + w), 2.0 * gamma[i] * (ca + u))
        })
        .collect()
}

/// [`ground_flat_plate_2d`] below a free surface (a constant-pressure
/// boundary, AVL's `IZsym = −1`) at height `h_over_c` above the plate:
/// the image has the plate's own circulation, so the surface cuts the
/// lift. Returns `(cl_α, cm_α, cl_αα)` as [`ground_flat_plate_2d`] does
/// (`cl_αα` tends to `+cl_α²/(8π h/c)` far away). The lift slopes do not
/// depend on the side of the plane, but `cl_αα` does: it is computed with
/// the image below the plate (a plate above the plane, where the image
/// speeds the flow up, as in T465); for a plate below the plane (a
/// hydrofoil under the surface) it has the other sign (T2038).
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 and 11.1; the linearized free surface at infinite Froude number is
/// a symmetry plane for the potential's perturbation with images of the
/// same sign (Newman, *Marine Hydrodynamics*, section 6.18).
pub fn free_surface_flat_plate_2d(h_over_c: f64, n: usize) -> (f64, f64, f64) {
    image_flat_plate_2d(h_over_c, n, 1.0)
}

/// The lumped-vortex plate with one image row at depth `2h`, circulation
/// `image` times the plate's (−1 ground, +1 free surface).
fn image_flat_plate_2d(h_over_c: f64, n: usize, image: f64) -> (f64, f64, f64) {
    let dx = 1.0 / n as f64;
    let xv: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let xc = (i as f64 + 0.75) * dx;
        for (cell, &x) in row.iter_mut().zip(&xv) {
            let d = xc - x;
            // Bound vortex and its image (2h away, `image` times as strong).
            *cell = (-1.0 / d - image * d / (d * d + 4.0 * h_over_c * h_over_c)) / (2.0 * PI);
        }
        // Tangency w + V α = 0 per unit α and V.
        row[n] = -1.0;
    }
    let gamma = solve_dense(a);
    let cl: f64 = 2.0 * gamma.iter().sum::<f64>();
    let cm: f64 = -2.0
        * gamma
            .iter()
            .zip(&xv)
            .map(|(g, x)| g * (x - 0.25))
            .sum::<f64>();
    // The image's streamwise velocity at each bound vortex:
    // u = image Γ_j 2h / (2π (d² + 4h²)).
    let h2 = 2.0 * h_over_c;
    let claa: f64 = 2.0
        * gamma
            .iter()
            .zip(&xv)
            .map(|(gi, xi)| {
                let u: f64 = gamma
                    .iter()
                    .zip(&xv)
                    .map(|(gj, xj)| image * gj * h2 / (2.0 * PI * ((xi - xj).powi(2) + h2 * h2)))
                    .sum();
                gi * u
            })
            .sum::<f64>();
    (cl, cm, claa)
}

/// Lift and quarter-chord moment slopes `(cl_α, cm_α)` per radian of a
/// two-dimensional flat plate of chord 1 midway between the floor and
/// ceiling of a closed tunnel of height `h_over_c`: the walls reflect the
/// plate into an image row at heights `kH`, `k = ±1 .. ±k_max`, with
/// circulation `(−1)^k Γ`. Lumped vortices as in
/// [`ground_flat_plate_2d`] with `n` panels. The classical correction
/// for small `c/H` gives `cl_α ≈ 2π (1 + 2σ)`, `σ = (π²/48)(c/H)²`: the
/// walls' streamline curvature both scales the lift (`cl = cl_t (1 − σ)`)
/// and adds the angle `σ cl_t/(2π)`.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., section
/// 5.4 (lumped vortex element) with images; Barlow, Rae and Pope,
/// *Low-Speed Wind Tunnel Testing*, 3rd ed., section 9.2 (streamline
/// curvature, two-dimensional tests).
pub fn channel_flat_plate_2d(h_over_c: f64, n: usize, k_max: u32) -> (f64, f64) {
    image_row_flat_plate_2d(h_over_c, n, k_max, |k| if k % 2 == 0 { 1.0 } else { -1.0 })
}

/// [`channel_flat_plate_2d`] for a plate midway between a rigid floor and
/// a free surface (a constant-pressure boundary) of depth `h_over_c`: the
/// images at `kH` have signs `s(k)` = +, −, −, +, +, ... for k = 1, 2, 3,
/// ... and `s(−k) = (−1)^k s(k)` (each surface reflection keeps the sign,
/// each floor reflection flips it). The odd pairs have opposite signs, so
/// their normal velocities cancel at the plate and the slopes equal those
/// of a closed tunnel of depth `2H` (the lib test checks this to 1e-12).
///
/// Source: Newman, *Marine Hydrodynamics*, section 6.18 (images at a
/// free surface at infinite Froude number); Katz and Plotkin, section 5.4.
pub fn floor_and_surface_flat_plate_2d(h_over_c: f64, n: usize, k_max: u32) -> (f64, f64) {
    let positive = |k: i32| if (k % 4) / 2 == 1 { -1.0 } else { 1.0 };
    image_row_flat_plate_2d(h_over_c, n, k_max, |k| {
        if k > 0 {
            positive(k)
        } else if k % 2 == 0 {
            positive(-k)
        } else {
            -positive(-k)
        }
    })
}

/// The lumped-vortex plate with images at `kH`, `k = ±1 .. ±k_max`, of
/// circulation `sign(k)` times the plate's.
fn image_row_flat_plate_2d(
    h_over_c: f64,
    n: usize,
    k_max: u32,
    sign: impl Fn(i32) -> f64,
) -> (f64, f64) {
    let dx = 1.0 / n as f64;
    let xv: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let xc = (i as f64 + 0.75) * dx;
        for (cell, &x) in row.iter_mut().zip(&xv) {
            let d = xc - x;
            let mut w = -1.0 / d;
            for k in 1..=k_max as i32 {
                let z = f64::from(k) * h_over_c;
                w -= (sign(k) + sign(-k)) * d / (d * d + z * z);
            }
            *cell = w / (2.0 * PI);
        }
        row[n] = -1.0;
    }
    let gamma = solve_dense(a);
    let cl: f64 = 2.0 * gamma.iter().sum::<f64>();
    let cm: f64 = -2.0
        * gamma
            .iter()
            .zip(&xv)
            .map(|(g, x)| g * (x - 0.25))
            .sum::<f64>();
    (cl, cm)
}

/// Lift and own quarter-chord moment slopes `(cl_α, cm_α)` per radian of
/// each of several two-dimensional flat plates of chord 1, parallel to the
/// stream, with leading edges at `(x, z)` (z up), in each other's field
/// (a biplane or tandem in 2D), optionally under a free surface at height
/// `surface` (a constant-pressure boundary: images of the same sign
/// mirrored at `2 surface − z`). Lumped vortices on `n` panels per plate
/// as in [`ground_flat_plate_2d`]; a vortex Γ at `(x0, z0)` induces
/// `w = −Γ (x − x0)/(2π r²)` at `(x, z)`.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 and 11.1 (several lifting elements in one system); Newman, *Marine
/// Hydrodynamics*, section 6.18 (the free-surface image).
pub fn plates_flat_2d(plates: &[(f64, f64)], surface: Option<f64>, n: usize) -> Vec<(f64, f64)> {
    plates_with_image_2d(plates, surface.map(|h| (h, 1.0)), n)
}

/// [`plates_flat_2d`] with a general image plane `(z, sign)`: the images
/// mirror at `2z − z_vortex` with `sign` times the circulation (+1 a free
/// surface, −1 a rigid ground, AVL's `IZsym = 1`).
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4, 5.6 (ground images) and 11.1.
pub fn plates_with_image_2d(
    plates: &[(f64, f64)],
    image: Option<(f64, f64)>,
    n: usize,
) -> Vec<(f64, f64)> {
    let dx = 1.0 / n as f64;
    let m = plates.len() * n;
    // Vortex positions plate by plate.
    let xv: Vec<(f64, f64)> = plates
        .iter()
        .flat_map(|&(x0, z0)| (0..n).map(move |j| (x0 + (j as f64 + 0.25) * dx, z0)))
        .collect();
    let w_at = |(x, z): (f64, f64), (x0, z0): (f64, f64)| {
        let (ddx, ddz) = (x - x0, z - z0);
        -ddx / (2.0 * PI * (ddx * ddx + ddz * ddz))
    };
    let mut a = vec![vec![0.0; m + 1]; m];
    for (i, row) in a.iter_mut().enumerate() {
        let (x0, z0) = plates[i / n];
        let c = (x0 + ((i % n) as f64 + 0.75) * dx, z0);
        for (cell, &v) in row.iter_mut().zip(&xv) {
            *cell = w_at(c, v);
            if let Some((h, sign)) = image {
                *cell += sign * w_at(c, (v.0, 2.0 * h - v.1));
            }
        }
        row[m] = -1.0;
    }
    let gamma = solve_dense(a);
    plates
        .iter()
        .enumerate()
        .map(|(p, &(x0, _))| {
            let g = &gamma[p * n..(p + 1) * n];
            let cl = 2.0 * g.iter().sum::<f64>();
            let cm = -2.0
                * g.iter()
                    .zip(&xv[p * n..(p + 1) * n])
                    .map(|(g, v)| g * (v.0 - x0 - 0.25))
                    .sum::<f64>();
            (cl, cm)
        })
        .collect()
}

/// Weissinger's 3/4-chord ("L-method") span load of a straight-tapered,
/// swept, flat half wing mirrored at y = 0: `n` equal strips over the half
/// span `half_span`, root chord `c_root` with its leading edge at x = 0,
/// tip chord `c_tip` with its leading edge at `x_tip`. Each strip carries
/// one horseshoe vortex, bound along its quarter-chord line between the
/// strip edges and trailing to x = +∞, with the flow-tangency point at
/// the three-quarter chord of the strip's middle; the mirror strips at
/// −y carry the same circulation. Returns each strip's circulation `Γ`
/// per unit free-stream speed and unit `sin α` (exact Biot-Savart, no
/// vortex core, `1/(4π)` exact).
///
/// Source: J. Weissinger, *The Lift Distribution of Swept-Back Wings*,
/// NACA TM 1120, 1947; Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd
/// ed., section 12.2 (the horseshoe lattice with one chordwise vortex).
pub fn weissinger_circulation(
    half_span: f64,
    c_root: f64,
    x_tip: f64,
    c_tip: f64,
    n: usize,
) -> Vec<f64> {
    let le = |y: f64| x_tip * y / half_span;
    let chord = |y: f64| c_root + (c_tip - c_root) * y / half_span;
    let edge = |j: usize| half_span * j as f64 / n as f64;
    let quarter = |y: f64| [le(y) + 0.25 * chord(y), y, 0.0];
    // Downwash w at p of a unit horseshoe a -> b (bound) with legs to +x.
    let w_at = |p: [f64; 3], a: [f64; 3], b: [f64; 3]| {
        let r1 = [a[0] - p[0], a[1] - p[1], a[2] - p[2]];
        let r2 = [b[0] - p[0], b[1] - p[1], b[2] - p[2]];
        let n1 = (r1[0] * r1[0] + r1[1] * r1[1] + r1[2] * r1[2]).sqrt();
        let n2 = (r2[0] * r2[0] + r2[1] * r2[1] + r2[2] * r2[2]).sqrt();
        // Bound leg: (r1 x r2) (1/|r1| + 1/|r2|) / (|r1||r2| + r1.r2).
        let cz = r1[0] * r2[1] - r1[1] * r2[0];
        let dot = r1[0] * r2[0] + r1[1] * r2[1] + r1[2] * r2[2];
        let mut w = cz * (1.0 / n1 + 1.0 / n2) / (n1 * n2 + dot);
        // Trailing legs (a to +inf reversed, b to +inf), z = 0 plane.
        w += (1.0 - r1[0] / n1) / r1[1];
        w -= (1.0 - r2[0] / n2) / r2[1];
        w / (4.0 * PI)
    };
    let mirror = |q: [f64; 3]| [q[0], -q[1], q[2]];
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        let yc = 0.5 * (edge(i) + edge(i + 1));
        let p = [le(yc) + 0.75 * chord(yc), yc, 0.0];
        for (j, cell) in row.iter_mut().take(n).enumerate() {
            let (qa, qb) = (quarter(edge(j)), quarter(edge(j + 1)));
            // The mirror runs from -y_b to -y_a, keeping the sense of rotation.
            *cell = w_at(p, qa, qb) + w_at(p, mirror(qb), mirror(qa));
        }
        // Tangency: w + sin(alpha) = 0 per unit sin(alpha).
        row[n] = -1.0;
    }
    solve_dense(a)
}

/// Flap effectiveness `cl_δ/cl_α` of AVL's element-fraction flap model on
/// a 2D flat plate of `n` equal lumped-vortex panels (vortex at each
/// panel's quarter point, tangency at its three-quarter point, as AVL's
/// `Nchord n` with `Cspace 0`): each panel's normal turns by `f δ`, `f`
/// the part of the panel's chord behind the hinge `x_hinge` (AVL's
/// `FRACTE − FRACLE` in `amake.f` MAKESURF). Tends to thin-airfoil
/// theory ([`flap_effectiveness`]) as `n` grows.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 and 11.1 (discrete vortex method); AVL 3.52 `amake.f` lines 541
/// to 549.
pub fn element_fraction_flap_2d(x_hinge: f64, n: usize) -> f64 {
    let dx = 1.0 / n as f64;
    let edges: Vec<f64> = (0..=n).map(|j| j as f64 * dx).collect();
    let vortex: Vec<f64> = (0..n).map(|j| (j as f64 + 0.25) * dx).collect();
    let control: Vec<f64> = (0..n).map(|j| (j as f64 + 0.75) * dx).collect();
    element_fraction_flap_at(&edges, &vortex, &control, x_hinge)
}

/// [`element_fraction_flap_2d`] on panels with the given `edges` (n + 1
/// chord fractions from 0 to 1), lumped vortices at `vortex` and tangency
/// points at `control` (n each), such as AVL's cosine spacing
/// (`volar_geom::spacing::cspacer`).
pub fn element_fraction_flap_at(
    edges: &[f64],
    vortex: &[f64],
    control: &[f64],
    x_hinge: f64,
) -> f64 {
    let n = vortex.len();
    let solve_with = |rhs: &dyn Fn(usize) -> f64| {
        let mut a = vec![vec![0.0; n + 1]; n];
        for (i, row) in a.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().take(n).enumerate() {
                *cell = -1.0 / (2.0 * PI * (control[i] - vortex[j]));
            }
            row[n] = -rhs(i);
        }
        2.0 * solve_dense(a).iter().sum::<f64>()
    };
    let frac = |i: usize| {
        let (x0, x1) = (edges[i], edges[i + 1]);
        ((x1 - x_hinge.clamp(x0, x1)) / (x1 - x0)).clamp(0.0, 1.0)
    };
    solve_with(&frac) / solve_with(&|_| 1.0)
}

/// Lift slope `cl_α` per radian of a 2D flat plate of chord 1 made of
/// lumped vortices at `vortex` with tangency points at `control` (chord
/// fractions), such as AVL's spacing with a `CLAF` lift-slope factor
/// (`volar_geom::spacing::cspacer`), which moves the control points.
///
/// Source: Katz and Plotkin, *Low-Speed Aerodynamics*, 2nd ed., sections
/// 5.4 and 11.1.
pub fn lumped_plate_lift_slope(vortex: &[f64], control: &[f64]) -> f64 {
    let n = vortex.len();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (i, row) in a.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().take(n).enumerate() {
            *cell = -1.0 / (2.0 * PI * (control[i] - vortex[j]));
        }
        row[n] = -1.0;
    }
    2.0 * solve_dense(a).iter().sum::<f64>()
}

/// The limit as `N → ∞` of a sequence `v(N)` from a wall tunnel with `N`
/// image pairs (T485): the last four points fit
/// `v = L − a/N − b ln N/N² + c/N²` exactly, and with five or more points
/// the last five also fit an added `d/N³`. Returns `(L, residual)`, the
/// residual being `|L₄ − L₅|` (`f64::NAN` with only four points).
///
/// Source: Richardson extrapolation with a logarithmic term, as for
/// lifting-line expansions in the aspect ratio (Van Dyke, *Perturbation
/// Methods in Fluid Mechanics*, 1975, section 9.5).
pub fn tunnel_limit(points: &[(u32, f64)]) -> (f64, f64) {
    assert!(points.len() >= 4, "tunnel_limit needs four points");
    let row = |n: u32, v: f64, k: usize| {
        let n = f64::from(n);
        let all = [
            1.0,
            -1.0 / n,
            -n.ln() / (n * n),
            1.0 / (n * n),
            1.0 / (n * n * n),
        ];
        let mut r: Vec<f64> = all[..k].to_vec();
        r.push(v);
        r
    };
    let fit = |pts: &[(u32, f64)]| {
        let k = pts.len();
        solve_dense(pts.iter().map(|&(n, v)| row(n, v, k)).collect())[0]
    };
    let l4 = fit(&points[points.len() - 4..]);
    let residual = if points.len() >= 5 {
        (l4 - fit(&points[points.len() - 5..])).abs()
    } else {
        f64::NAN
    };
    (l4, residual)
}

/// Gaussian elimination with partial pivoting of an augmented matrix.
fn solve_dense(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .unwrap_or(col);
        a.swap(col, piv);
        let (top, rest) = a.split_at_mut(col + 1);
        let pivot = &top[col];
        for row in rest {
            let f = row[col] / pivot[col];
            for (cell, p) in row.iter_mut().zip(pivot).skip(col) {
                *cell -= f * p;
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (a[r][n] - s) / a[r][r];
    }
    x
}

#[cfg(test)]
mod tests {

    #[test]
    fn doublet_line_velocity_matches_slender_crossflow_part() {
        let body = [[-2.0, 0.3, 0.0], [0.0, 0.3, 1.0], [2.0, 0.3, 0.0]];
        for p in [[0.5, 3.0, 1.0], [-4.0, 0.0, 2.0], [1.0, -2.0, -1.5]] {
            let [_, v, w] = doublet_line_velocity(&body, p, 4000);
            let [ws, _] = slender_body_velocity(&body, p, 4000);
            assert!((w - ws).abs() < 1e-15, "{w} {ws}");
            // Mirror in y: v is odd.
            let [_, vm, _] = doublet_line_velocity(&body, [p[0], -p[1], p[2]], 4000);
            assert!((v + vm).abs() < 1e-15, "{v} {vm}");
        }
    }

    #[test]
    fn source_line_velocity_matches_slender_axial_part() {
        let body = [[-2.0, 0.3, 0.0], [0.0, 0.3, 1.0], [2.0, 0.3, 0.0]];
        for p in [[0.5, 3.0, 1.0], [-4.0, 0.0, 2.0], [1.0, -2.0, -1.5]] {
            let [u, _, _] = source_line_velocity(&body, p, 4000);
            let [_, us] = slender_body_velocity(&body, p, 4000);
            assert!((u - us).abs() < 1e-15, "{u} {us}");
        }
        // Far away, beside the closed body: the source-sink pair's field,
        // u = Vol/(4 pi r^3) along x, nothing across.
        let [u, v, w] = source_line_velocity(&body, [0.0, 400.0, 0.3], 20_000);
        let want = PI * 4.0 / 3.0 / (4.0 * PI * 400f64.powi(3));
        assert!((u / want - 1.0).abs() < 1e-4 && v.abs() < 1e-12 && w.abs() < 1e-15);
    }

    #[test]
    fn lifting_line_lift_elliptic() {
        let ell = |e: f64| (1.0 - e * e).sqrt();
        for ar in [4.0, 8.0, 16.0] {
            let cl = lifting_line_lift(ell, ar, |_| 0.1, 40);
            let want = 2.0 * PI * 0.1 / (1.0 + 2.0 / ar);
            assert!((cl / want - 1.0).abs() < 1e-10, "{ar}: {cl} vs {want}");
        }
        // Linear in the twist, and only its symmetric part lifts.
        let rect = |_: f64| 1.0;
        let a = lifting_line_lift(rect, 8.0, |e| 0.1 * (1.0 - e * e), 60);
        let b = lifting_line_lift(rect, 8.0, |e| 0.1 * (1.0 - e * e) + 0.3 * e, 60);
        assert!((a - b).abs() < 1e-12 && a > 0.0, "{a} {b}");
    }

    #[test]
    fn slender_body_velocity_limits() {
        // A long cylinder: the 2D crossflow field at the middle, and no
        // axial velocity (a constant radius has no sources).
        let cyl = [[-500.0, 0.0, 1.0], [500.0, 0.0, 1.0]];
        for (y, dz) in [(2.0, 0.0), (3.0, 1.0), (1.5, 2.5)] {
            let [w, u] = slender_body_velocity(&cyl, [0.0, y, dz], 200_000);
            let r2: f64 = y * y + dz * dz;
            let w2 = (y * y - dz * dz) / (r2 * r2);
            assert!((w - w2).abs() < 1e-4 * w2.abs(), "{y} {dz}: {w} vs {w2}");
            assert!(u.abs() < 1e-12, "{u}");
        }
        // Far away: a point dipole of moment 2 Vol (upwash at the side) and
        // a source-sink pair for the axial part (u = Vol/(4 pi r^3) at the side).
        let body = [[-2.0, 0.0, 0.0], [0.0, 0.0, 1.0], [2.0, 0.0, 0.0]];
        let vol = PI * 4.0 / 3.0;
        let r = 400.0;
        let [w, u] = slender_body_velocity(&body, [0.0, r, 0.0], 20_000);
        let w3 = 2.0 * vol / (4.0 * PI * r * r * r);
        assert!((w / w3 - 1.0).abs() < 1e-4, "{w} vs {w3}");
        assert!((u / (0.5 * w3) - 1.0).abs() < 1e-4, "{u}");
    }
    use super::*;

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs().max(f64::MIN_POSITIVE)
    }

    /// The lifting-line solver reproduces the elliptic wing's closed form.
    #[test]
    fn lifting_line_yaw_needs_symmetric_and_antisymmetric_load() {
        let rect = |_: f64| 1.0;
        let sym = lifting_line_yawing_moment(rect, 8.0, |_| 0.1, 100);
        let anti = lifting_line_yawing_moment(rect, 8.0, |e| 0.1 * e, 100);
        assert!(sym.abs() < 1e-15 && anti.abs() < 1e-15, "{sym} {anti}");
        // Bilinear: doubling either part doubles Cn; the right wing at the
        // higher angle carries more induced drag, so the nose yaws right.
        let both = |a: f64, r: f64| lifting_line_yawing_moment(rect, 8.0, move |e| a + r * e, 100);
        let base = both(0.1, 0.05);
        assert!(base > 0.0, "{base}");
        assert!((both(0.2, 0.05) / base - 2.0).abs() < 1e-10);
        assert!((both(0.1, 0.1) / base - 2.0).abs() < 1e-10);
    }

    #[test]
    fn biplane_sigma_matches_millikans_fit() {
        let mut last = 1.0;
        for g in [0.05, 0.1, 0.15, 0.2, 0.3, 0.5] {
            let (s, fit) = (biplane_sigma(g), biplane_sigma_fit(g));
            assert!((s / fit - 1.0).abs() < 0.01, "{g}: {s} {fit}");
            assert!(s < last, "{g}: falls with the gap");
            last = s;
        }
    }

    #[test]
    fn rect_tunnel_delta_is_the_image_lattice_sum() {
        // Brute-force symmetric lattice sum (converges like 1/M).
        let brute = |b: f64, h: f64, m: i32| {
            let mut s = 0.0;
            for j in -m..=m {
                for k in -m..=m {
                    if j == 0 && k == 0 {
                        continue;
                    }
                    let (y, z) = (f64::from(j) * b, f64::from(k) * h);
                    let r2 = y * y + z * z;
                    let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
                    s += sign * (y * y - z * z) / (r2 * r2);
                }
            }
            b * h / (8.0 * PI) * s
        };
        for (b, h) in [(1.0, 1.0), (1.0, 0.7), (1.43, 1.0)] {
            let d = rect_tunnel_delta(b, h);
            let (d200, d400) = (brute(b, h, 200), brute(b, h, 400));
            // Richardson in 1/M.
            let lim = 2.0 * d400 - d200;
            assert!((d / lim - 1.0).abs() < 1e-4, "{b} {h}: {d} vs {lim}");
        }
        assert!((rect_tunnel_delta(1.0, 1.0) - 0.1368).abs() < 1e-4);
        // Wide tunnel: the side walls go away.
        let (b, h) = (20.0, 1.0);
        let channel = channel_wall_upwash(1.0 / (h * h)) * b * h;
        assert!((rect_tunnel_delta(b, h) / channel - 1.0).abs() < 1e-12);
    }

    #[test]
    fn channel_wall_upwash_is_the_image_sum() {
        // Γ b = CL V S / 2; images ±n at nH, signs (−1)^n, semi-infinite
        // legs: w/V = −(CL S/2) Σ 2 (−1)^n / (n² H²) / (4π).
        let (s, h) = (0.3, 2.0);
        let sum: f64 = (1..200_000)
            .map(|n| {
                let n = f64::from(n);
                let sign = if n % 2.0 == 0.0 { 1.0 } else { -1.0 };
                2.0 * sign / (n * n * h * h)
            })
            .sum();
        let up = -(s / 2.0) * sum / (4.0 * PI);
        assert!((up / channel_wall_upwash(s / (h * h)) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn span_loads_integrate_to_two() {
        let taper = |e: f64| 1.0 - 0.6 * e;
        let ell = |e: f64| (1.0 - e * e).max(0.0).sqrt();
        let n = 2000;
        let h = 2.0 / f64::from(n);
        let integral = |f: &dyn Fn(f64) -> f64| -> f64 {
            (0..n).map(|k| f(-1.0 + (f64::from(k) + 0.5) * h) * h).sum()
        };
        let sch = integral(&|e| schrenk_span_load(taper, e));
        assert!((sch - 2.0).abs() < 1e-4, "{sch}");
        // The ellipse's lifting-line load is the ellipse itself.
        for eta in [-0.9, -0.3, 0.0, 0.5, 0.95] {
            let ll = lifting_line_span_load(ell, 7.0, |_| 1.0, 40, eta);
            assert!((ll - 4.0 / PI * ell(eta)).abs() < 1e-10, "{eta}: {ll}");
            let s = schrenk_span_load(ell, eta);
            assert!((s - 4.0 / PI * ell(eta)).abs() < 1e-5, "{eta}: {s}");
        }
    }

    #[test]
    fn trefftz_optimum_of_known_systems() {
        let rich = |t: &[&[(f64, f64)]], p: f64| {
            2.0 * trefftz_optimum_efficiency(t, p / 2.0) - trefftz_optimum_efficiency(t, p)
        };
        // Flat wing: the elliptic load, e = 1 (raw: 1 + 1/n).
        let flat: &[(f64, f64)] = &[(-1.0, 0.0), (1.0, 0.0)];
        assert!((trefftz_optimum_efficiency(&[flat], 0.1) - 1.05).abs() < 1e-9);
        assert!((rich(&[flat], 0.1) - 1.0).abs() < 1e-9);
        let g = 0.4; // h/b = 0.2
        // Biplane: the optimum is at least Prandtl's elliptic-load value.
        let up: &[(f64, f64)] = &[(-1.0, g), (1.0, g)];
        let bi = rich(&[flat, up], 0.02);
        let prandtl = 2.0 / (1.0 + biplane_sigma(0.2));
        assert!(bi > prandtl && bi < 1.01 * prandtl, "{bi} {prandtl}");
        // Box wing against Prandtl's fit (1.04 + 2.81 h/b)/(1 + 0.45 h/b).
        let bx: &[(f64, f64)] = &[
            (0.0, g),
            (-1.0, g),
            (-1.0, 0.0),
            (1.0, 0.0),
            (1.0, g),
            (0.0, g),
        ];
        let fit = (1.04 + 2.81 * 0.2) / (1.0 + 0.45 * 0.2);
        let b = rich(&[bx], 0.02);
        assert!((b / fit - 1.0).abs() < 0.01, "{b} {fit}");
        // Winglets: between the flat wing and the box.
        let wl: &[(f64, f64)] = &[(-1.0, g), (-1.0, 0.0), (1.0, 0.0), (1.0, g)];
        let w = rich(&[wl], 0.02);
        assert!(w > 1.3 && w < b, "{w} {b}");
    }

    #[test]
    fn wing_body_kw_limits() {
        // No body: 1; K_W(B) grows with the body and stays below (1 + τ)².
        assert!((wing_body_kw(1e-9) - 1.0).abs() < 1e-6);
        let mut last = 1.0;
        for t in [0.1, 0.2, 0.3, 0.5, 0.8] {
            let k = wing_body_kw(t);
            assert!(k > last && k < (1.0 + t) * (1.0 + t), "{t}: {k}");
            last = k;
        }
        // The closed form at τ = 0.2 (pinned).
        assert!((wing_body_kw(0.2) - 1.16).abs() < 0.01);
    }

    #[test]
    fn spheroid_apparent_mass_limits() {
        // Near a sphere: k1 = k2 = 1/2; slender: k1 -> 0, k2 -> 1.
        let (k1, k2) = spheroid_apparent_mass(1.0001);
        assert!(
            (k1 - 0.5).abs() < 1e-3 && (k2 - 0.5).abs() < 1e-3,
            "{k1} {k2}"
        );
        let (k1, k2) = spheroid_apparent_mass(1000.0);
        assert!(k1 < 1e-4 && (k2 - 1.0).abs() < 1e-4, "{k1} {k2}");
        // α0 + 2 β0 = 2 (Lamb), so k1 and k2 are tied.
        for f in [2.0, 6.0, 10.0] {
            let (k1, k2) = spheroid_apparent_mass(f);
            let (a0, b0) = (2.0 * k1 / (1.0 + k1), 2.0 * k2 / (1.0 + k2));
            assert!((a0 + 2.0 * b0 - 2.0).abs() < 1e-12, "{f}");
        }
    }

    #[test]
    fn lifting_line_roll_damping_of_the_ellipse_is_the_closed_form() {
        for ar in [2.0, 4.0, 8.0, 20.0] {
            let got = lifting_line_roll_damping(|e| (1.0 - e * e).sqrt(), ar, 40);
            assert!(
                close(got, elliptic_roll_damping(ar), 1e-10),
                "AR {ar}: {got} vs {}",
                elliptic_roll_damping(ar)
            );
        }
        // Strip theory (no induced flow) is the large-AR limit: -a0/8 = -π/4.
        assert!(close(elliptic_roll_damping(1e9), -PI / 4.0, 1e-8));
    }

    /// The general rolling moment: linear in the twist, blind to its even
    /// part, equal to the roll damping for `twist(η) = η`, and the
    /// strip-theory limit `-π/2` for a sign step at large AR.
    #[test]
    fn rolling_moment_is_linear_and_antisymmetric() {
        let rect = |_: f64| 1.0;
        let step = |e: f64| if e > 0.0 { 1.0 } else { -1.0 };
        for ar in [4.0, 8.0, 20.0] {
            let one = lifting_line_rolling_moment(rect, ar, step, 60);
            let three = lifting_line_rolling_moment(rect, ar, |e| 3.0 * step(e), 60);
            assert!(close(three, 3.0 * one, 1e-12), "{ar}: {three} vs {one}");
            // Adding an even twist (washout) leaves Cl unchanged.
            let even = lifting_line_rolling_moment(rect, ar, |e| step(e) + 0.2 * e * e, 60);
            assert!(
                (even - one).abs() < 1e-12 * one.abs(),
                "{ar}: {even} vs {one}"
            );
            assert_eq!(
                lifting_line_rolling_moment(rect, ar, |e| e, 60),
                lifting_line_roll_damping(rect, ar, 60)
            );
            // Right wing up: right wing down is positive, so Cl < 0.
            assert!(one < 0.0);
        }
        // Strip theory (large AR, rectangle, c = S/b): each wing half
        // carries a0 c y per unit twist at arm y, so
        // Cl = -2 ∫0^(b/2) 2π c y dy / (S b) = -π/2. The step's Fourier
        // series converges slowly (60 terms: 3e-4 short).
        let big = lifting_line_rolling_moment(rect, 1e9, step, 60);
        assert!(close(big, -PI / 2.0, 5e-4), "{big}");
    }

    /// Lift-slope formulas: the textbook limits and the Göthert form.
    #[test]
    fn lift_slope_formulas() {
        // Large AR tends to the 2-D thin-airfoil 2π/β.
        for beta in [1.0, 0.8, 0.6] {
            assert!(close(elliptic_lift_slope(1e9, beta), 2.0 * PI / beta, 1e-8));
            assert!(close(helmbold_lift_slope(1e9, beta), 2.0 * PI / beta, 1e-8));
        }
        // Small AR: Jones's slender wing, π AR / 2, for both.
        assert!(close(elliptic_lift_slope(1e-9, 1.0), PI * 1e-9, 1e-8));
        assert!(close(helmbold_lift_slope(1e-9, 1.0), PI * 1e-9 / 2.0, 1e-8));
        // Göthert: slope(AR, β) = slope(AR β, 1) / β.
        for (ar, beta) in [(6.0, 0.8), (10.0, 0.6), (20.0, 0.714)] {
            let e = elliptic_lift_slope(ar * beta, 1.0) / beta;
            assert!(close(elliptic_lift_slope(ar, beta), e, 1e-15));
            let h = helmbold_lift_slope(ar * beta, 1.0) / beta;
            assert!(close(helmbold_lift_slope(ar, beta), h, 1e-15));
        }
        // AR 8 incompressible: 2π·8/10 and 2π·8/(2 + sqrt 68).
        assert!(close(elliptic_lift_slope(8.0, 1.0), 1.6 * PI, 1e-15));
        assert!(close(
            helmbold_lift_slope(8.0, 1.0),
            16.0 * PI / (2.0 + 68f64.sqrt()),
            1e-15
        ));
    }

    /// Helmbold-Diederich: zero sweep is Helmbold; sweep lowers the slope;
    /// at M = 0 the slope at sweep Λ equals Helmbold's at AR / cos Λ... in
    /// the AR² (1 + tan²Λ) = (AR / cos Λ)² sense.
    #[test]
    fn helmbold_diederich_limits() {
        for (ar, beta) in [(4.0, 1.0), (8.0, 0.8), (20.0, 0.6)] {
            assert_eq!(
                helmbold_diederich_lift_slope(ar, 0.0, beta),
                helmbold_lift_slope(ar, beta)
            );
            let mut last = f64::INFINITY;
            for deg in [0.0, 15.0, 30.0, 45.0, 60.0] {
                let s = helmbold_diederich_lift_slope(ar, f64::to_radians(deg), beta);
                assert!(s < last || deg == 0.0, "{ar} {deg}");
                last = s;
            }
        }
        let (ar, sw) = (6.0, 0.5_f64);
        let d = 2.0 + ((ar / sw.cos()).powi(2) + 4.0).sqrt();
        assert!(close(
            helmbold_diederich_lift_slope(ar, sw, 1.0),
            2.0 * PI * ar / d,
            1e-15
        ));
    }

    /// Lifting line for any chord: the elliptic chord gives the closed forms
    /// (`CL_α = 2π AR / (AR + 2)`, `e = 1`); other chords give `e < 1`.
    #[test]
    fn lifting_line_lift_slope_and_span_efficiency() {
        let ell = |e: f64| (1.0 - e * e).max(0.0).sqrt();
        for ar in [4.0, 8.0, 20.0] {
            let cla = lifting_line_lift_slope(ell, ar, 40);
            assert!(
                close(cla, elliptic_lift_slope(ar, 1.0), 1e-12),
                "{ar}: {cla}"
            );
            let e = lifting_line_span_efficiency(ell, ar, 40);
            assert!((e - 1.0).abs() < 1e-12, "{ar}: {e}");
            let rect = lifting_line_span_efficiency(|_| 1.0, ar, 60);
            assert!(rect < 1.0 && rect > 0.85, "{ar}: {rect}");
        }
    }

    /// The elliptic-load twist gives e = 1 and the design CL on any chord.
    #[test]
    fn elliptic_load_twist_gives_an_elliptic_load() {
        for (taper, ar, cl) in [(1.0, 6.0, 0.4), (0.4, 10.0, 0.7), (0.2, 8.0, 0.3)] {
            let ch = |e: f64| 1.0 - (1.0 - taper) * e;
            let (got_cl, e) =
                lifting_line_load(ch, ar, |eta| elliptic_load_twist(ch, ar, cl, eta), 40);
            assert!(close(got_cl, cl, 1e-10), "{taper} {ar}: {got_cl}");
            assert!((e - 1.0).abs() < 1e-10, "{taper} {ar}: {e}");
            // Twist is linear in the design CL.
            let t1 = elliptic_load_twist(ch, ar, cl, 0.3);
            let t2 = elliptic_load_twist(ch, ar, 2.0 * cl, 0.3);
            assert!(close(t2, 2.0 * t1, 1e-15));
        }
    }

    /// Thin-airfoil theory: a flat plate has neither zero-lift angle nor
    /// moment; a parabolic camber line z = 4 h x (1 − x) gives
    /// `α_L0 = −2h` and `cm_c/4 = −π h`; NACA 2412 gives the textbook
    /// −2.08° and −0.053.
    #[test]
    fn thin_airfoil_values() {
        assert_eq!(thin_airfoil(|_| 0.0, 100), (0.0, 0.0));
        let h = 0.03;
        let (al0, cm) = thin_airfoil(|x| 4.0 * h * (1.0 - 2.0 * x), 20000);
        assert!(close(al0, -2.0 * h, 1e-8), "{al0}");
        assert!(close(cm, -PI * h, 1e-8), "{cm}");
        for xh in [0.6, 0.7, 0.75, 0.8, 0.9] {
            let (al0, _) = thin_airfoil(|x| if x > xh { -1.0 } else { 0.0 }, 200_000);
            assert!((al0 - flap_effectiveness(xh)).abs() < 1e-5, "{xh}: {al0}");
        }
        let (al0, cm) = thin_airfoil(|x| naca4_camber_slope(0.02, 0.4, x), 20000);
        assert!(
            (al0.to_degrees() + 2.08).abs() < 0.01,
            "{}",
            al0.to_degrees()
        );
        assert!((cm + 0.053).abs() < 0.001, "{cm}");
    }

    /// Area and MAC against Simpson's rule, which is exact for the linear
    /// chord and its square, plus the textbook special cases.
    #[test]
    fn trapezoid_area_and_mac() {
        for (cr, ct, len) in [
            (1.0, 1.0, 3.0),
            (2.0, 0.5, 7.0),
            (0.0, 1.5, 2.0),
            (3.0, 0.0, 1.0),
        ] {
            let c = |f: f64| cr + f * (ct - cr);
            let simpson = |g: &dyn Fn(f64) -> f64| len / 6.0 * (g(0.0) + 4.0 * g(0.5) + g(1.0));
            let area = simpson(&c);
            let c2 = simpson(&|f| c(f) * c(f));
            assert!(close(trapezoid_area(cr, ct, len), area, 1e-15));
            assert!(close(trapezoid_mac(cr, ct), c2 / area, 1e-15));
        }
        assert_eq!(trapezoid_mac(1.25, 1.25), 1.25);
        assert!(close(trapezoid_mac(3.0, 0.0), 2.0, 1e-15));
        // Raymer's form with taper ratio 0.4.
        let (cr, lam) = (2.0, 0.4);
        let raymer = 2.0 / 3.0 * cr * (1.0 + lam + lam * lam) / (1.0 + lam);
        assert!(close(trapezoid_mac(cr, lam * cr), raymer, 1e-15));
    }

    #[test]
    fn speed_matches_hand_values() {
        assert!(close(point_vortex_speed(2.0 * PI, 1.0), 1.0, 1e-15));
        assert!(close(point_vortex_speed(-2.0 * PI, 0.5), 2.0, 1e-15));
        assert!(close(
            point_vortex_speed(1.0, 1.0),
            0.159_154_943_091_895_35,
            1e-15
        ));
        assert_eq!(point_vortex_speed(0.0, 3.0), 0.0);
        assert_eq!(point_vortex_speed(1.0, 0.0), f64::INFINITY);
    }

    #[test]
    fn velocity_is_tangential_with_the_right_magnitude_and_sense() {
        for &(g, x, y) in &[
            (1.0, 1.0, 0.0),
            (1.0, 0.0, 2.0),
            (-3.0, -1.5, 0.25),
            (0.7, 1e-6, -1e-6),
            (5.0, 1e6, 3e5),
        ] {
            let [u, v] = point_vortex_velocity(g, x, y);
            let r = f64::hypot(x, y);
            // Perpendicular to the radius.
            assert!((u * x + v * y).abs() <= 1e-15 * r * f64::hypot(u, v));
            // Magnitude.
            assert!(close(f64::hypot(u, v), point_vortex_speed(g, r), 1e-14));
            // Counter-clockwise for positive gamma: z of (r x V) has the sign of gamma.
            assert_eq!((x * v - y * u).signum(), g.signum());
        }
        // On the +x axis a positive vortex blows in +y.
        assert_eq!(point_vortex_velocity(2.0 * PI, 1.0, 0.0), [-0.0, 1.0]);
    }

    /// The line integral of the velocity round any circle about the vortex is
    /// the circulation (Kelvin / Stokes). Trapezoidal rule on a periodic
    /// integrand converges spectrally, so 64 points give round-off accuracy.
    #[test]
    fn circulation_round_a_circle_is_gamma() {
        for &(g, r) in &[(1.0, 1.0), (-2.5, 0.01), (10.0, 300.0)] {
            let n = 64;
            let mut sum = 0.0;
            for i in 0..n {
                let t = 2.0 * PI * f64::from(i) / f64::from(n);
                let (x, y) = (r * t.cos(), r * t.sin());
                let [u, v] = point_vortex_velocity(g, x, y);
                // dl = r (-sin t, cos t) dt
                sum += (u * -t.sin() + v * t.cos()) * r * (2.0 * PI / f64::from(n));
            }
            assert!(close(sum, g, 1e-13), "gamma {g}, r {r}: got {sum}");
        }
    }

    #[test]
    fn speed_scales_as_one_over_r() {
        for &r in &[1e-8, 1e-3, 1.0, 7.5, 1e9] {
            let a = point_vortex_speed(3.0, r);
            let b = point_vortex_speed(3.0, 2.0 * r);
            assert!(close(a, 2.0 * b, 1e-15));
        }
    }

    #[test]
    fn long_segment_is_a_2d_vortex_and_matches_two_semi_infinite_lines() {
        // Segment along +y through the origin, point 0.3 below it.
        let p = [0.0, 0.0, -0.3];
        let v = segment_velocity(p, [0.0, -1e8, 0.0], [0.0, 1e8, 0.0], 1.0);
        // Right-hand rule about +y: below the line the flow goes -x.
        assert!(close(v[0], -point_vortex_speed(1.0, 0.3), 1e-14), "{v:?}");
        assert_eq!([v[1], v[2]], [0.0, 0.0]);
        // A finite segment equals the difference of two semi-infinite lines
        // along its direction, starting at its two ends.
        let (a, b, q): ([f64; 3], [f64; 3], [f64; 3]) =
            ([0.1, -0.4, 0.2], [0.3, 0.9, -0.1], [0.7, 0.2, 0.5]);
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let e = [(b[0] - a[0]) / l, (b[1] - a[1]) / l, (b[2] - a[2]) / l];
        let s = segment_velocity(q, a, b, 2.0);
        let ra = semi_infinite_velocity(q, a, e, 2.0);
        let rb = semi_infinite_velocity(q, b, e, 2.0);
        for k in 0..3 {
            assert!((s[k] - (ra[k] - rb[k])).abs() <= 1e-14, "{s:?}");
        }
        // On the line: zero, not NaN.
        assert_eq!(
            segment_velocity([0.0, 5.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0),
            [0.0; 3]
        );
        assert_eq!(
            semi_infinite_velocity([3.0, 0.0, 0.0], [0.0; 3], [1.0, 0.0, 0.0], 1.0),
            [0.0; 3]
        );
    }

    #[test]
    fn semi_infinite_line_gives_half_the_2d_value_at_its_start() {
        // Level with the start (cos t1 = 0): half of gamma / (2 pi h).
        let v = semi_infinite_velocity([0.0, 0.0, 0.4], [0.0; 3], [1.0, 0.0, 0.0], 1.0);
        assert!(
            close(v[1], -0.5 * point_vortex_speed(1.0, 0.4), 1e-15),
            "{v:?}"
        );
        // Far along the line: the full 2-D value.
        let v = semi_infinite_velocity([1e9, 0.0, 0.4], [0.0; 3], [1.0, 0.0, 0.0], 1.0);
        assert!(close(v[1], -point_vortex_speed(1.0, 0.4), 1e-15), "{v:?}");
    }

    #[test]
    fn horseshoe_without_bound_leg_is_the_two_trailing_legs() {
        let (p, a, b) = ([0.2, 0.1, 0.3], [0.0, -0.5, 0.0], [0.1, 0.5, 0.05]);
        let with = horseshoe_velocity(p, a, b, true, 1.0);
        let without = horseshoe_velocity(p, a, b, false, 1.0);
        let seg = segment_velocity(p, a, b, 1.0);
        for k in 0..3 {
            assert!((with[k] - without[k] - seg[k]).abs() <= 1e-16);
        }
    }

    #[test]
    fn doublet_on_and_off_axis() {
        // On the axis: V = 2 m / (4 pi r^3); in the plane: -m / (4 pi r^3).
        let m = [0.0, 0.0, 2.0];
        let on = doublet_velocity([0.0, 0.0, 3.0], m);
        assert!(close(on[2], 2.0 * 2.0 / (4.0 * PI * 27.0), 1e-15));
        let side = doublet_velocity([3.0, 0.0, 0.0], m);
        assert!(close(side[2], -2.0 / (4.0 * PI * 27.0), 1e-15));
        assert_eq!([side[0], side[1]], [0.0, 0.0]);
    }

    mod props {
        use super::super::*;
        use proptest::prelude::*;

        proptest! {
            /// Linear in gamma: velocity(a g) = a velocity(g).
            #[test]
            fn velocity_is_linear_in_gamma(
                g in -1e3f64..1e3, a in -1e3f64..1e3,
                x in -1e3f64..1e3, y in -1e3f64..1e3,
            ) {
                prop_assume!(x.abs() + y.abs() > 1e-3);
                let v1 = point_vortex_velocity(a * g, x, y);
                let v0 = point_vortex_velocity(g, x, y);
                for k in 0..2 {
                    let want = a * v0[k];
                    prop_assert!((v1[k] - want).abs() <= 1e-12 * (want.abs() + f64::MIN_POSITIVE) + 1e-300);
                }
            }

            /// Point symmetry: the velocity at -p is minus the velocity at p.
            #[test]
            fn velocity_is_odd_in_position(
                g in -1e3f64..1e3, x in -1e3f64..1e3, y in -1e3f64..1e3,
            ) {
                prop_assume!(x.abs() + y.abs() > 1e-3);
                let a = point_vortex_velocity(g, x, y);
                let b = point_vortex_velocity(g, -x, -y);
                prop_assert_eq!(a[0], -b[0]);
                prop_assert_eq!(a[1], -b[1]);
            }
        }
    }

    #[test]
    fn roll_due_to_yaw_rate_tends_to_strip_theory() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [4.0, 8.0, 20.0, 50.0] {
            let want = 0.125 + (ar + 2.0) / (8.0 * (ar + 4.0));
            let got = lifting_line_roll_due_to_yaw_rate(ellipse, ar, 40);
            assert!((got - want).abs() < 1e-4, "AR {ar}: {got} {want}");
        }
        // Strip theory at large AR: 1/3 rectangular, 1/4 elliptic.
        let rect = lifting_line_roll_due_to_yaw_rate(|_| 1.0, 2000.0, 60);
        assert!((rect - 1.0 / 3.0).abs() < 2e-3, "{rect}");
        let ell = lifting_line_roll_due_to_yaw_rate(ellipse, 2000.0, 40);
        assert!((ell - 0.25).abs() < 1e-3, "{ell}");
    }

    #[test]
    fn yaw_due_to_roll_rate_of_the_elliptic_wing() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [4.0, 8.0, 20.0, 50.0] {
            let want = -0.125 + 3.0 / (4.0 * (ar + 4.0));
            let got = lifting_line_yaw_due_to_roll_rate(ellipse, ar, 40);
            assert!((got - want).abs() < 1e-4, "AR {ar}: {got} {want}");
        }
    }

    #[test]
    fn yaw_damping_of_the_elliptic_wing() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [4.0, 8.0, 20.0, 50.0] {
            let want = -3.0 * (ar + 2.0) / (8.0 * PI * ar * (ar + 4.0));
            let got = lifting_line_yaw_damping(ellipse, ar, 40);
            assert!((got / want - 1.0).abs() < 1e-3, "AR {ar}: {got} {want}");
        }
    }

    #[test]
    fn hinge_moment_per_alpha_has_its_closed_form() {
        for xh in [0.6, 0.7, 0.8, 0.85] {
            let th = (1.0f64 - 2.0 * xh).acos();
            let c = th.cos();
            let f = |t: f64| t * c + t.sin() * c - t.sin() - t / 2.0 - (2.0 * t).sin() / 4.0;
            let want = f(PI) - f(th);
            let (ha, hd) = thin_airfoil_hinge_moments(xh, 200_000);
            assert!((ha / want - 1.0).abs() < 1e-9, "{xh}: {ha} {want}");
            // The flap's own load is larger per radian than the plate's.
            assert!(hd > ha && ha > 0.0, "{xh}: {ha} {hd}");
        }
    }

    #[test]
    fn ground_lifting_line_tends_to_free_air() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [6.0, 12.0] {
            for (name, c) in [
                ("rect", &(|_: f64| 1.0) as &dyn Fn(f64) -> f64),
                ("ell", &ellipse),
            ] {
                let (cl, _) = ground_lifting_line(c, ar, 1e4, |_| 1.0, 400);
                let (_, clp) = ground_lifting_line(c, ar, 1e4, |eta| eta, 400);
                let want_cl = lifting_line_lift_slope(c, ar, 60);
                let want_clp = lifting_line_roll_damping(c, ar, 60);
                assert!(
                    (cl / want_cl - 1.0).abs() < 2e-3,
                    "{name} {ar}: {cl} {want_cl}"
                );
                assert!(
                    (clp / want_clp - 1.0).abs() < 2e-3,
                    "{name} {ar}: {clp} {want_clp}"
                );
            }
            // The ground raises the lift slope and the roll damping.
            let (near, _) = ground_lifting_line(|_| 1.0, ar, 0.1, |_| 1.0, 400);
            let (far, _) = ground_lifting_line(|_| 1.0, ar, 1e4, |_| 1.0, 400);
            assert!(near > 1.05 * far, "{ar}: {near} {far}");
        }
    }

    #[test]
    fn ground_lifting_line_induced_drag() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [6.0, 10.0] {
            // Free air: CDi = CL²/(π AR e), e = 1 for the ellipse and the
            // Fourier solver's e for the rectangle.
            let (cl, _, cdi) = ground_lifting_line_loads(ellipse, ar, 1e4, |_| 1.0, 400);
            let e = cl * cl / (PI * ar * cdi);
            assert!((e - 1.0).abs() < 2e-3, "{ar}: elliptic e {e}");
            let (cl, _, cdi) = ground_lifting_line_loads(|_| 1.0, ar, 1e4, |_| 1.0, 400);
            let want = lifting_line_span_efficiency(|_| 1.0, ar, 60);
            let e = cl * cl / (PI * ar * cdi);
            assert!(
                (e / want - 1.0).abs() < 2e-3,
                "{ar}: rectangular e {e} {want}"
            );
            // The ground cuts the induced drag at a given lift.
            let (cl, _, cdi) = ground_lifting_line_loads(ellipse, ar, 0.1, |_| 1.0, 400);
            assert!(cl * cl / (PI * ar * cdi) > 1.3, "{ar}: ground");
        }
    }

    #[test]
    fn horseshoe_upwash_limits() {
        let (a, b) = ([0.0, -0.5, 0.0], [0.0, 0.5, 0.0]);
        // Far behind: two infinite lines, 2/(π b) down.
        let far = horseshoe_upwash(a, b, [1e7, 0.0, 0.0]);
        assert!((far + 2.0 / PI).abs() < 1e-6, "{far}");
        // Upwash ahead, symmetric in y and z.
        let p = horseshoe_upwash(a, b, [-1.0, 0.2, 0.1]);
        assert!(p > 0.0);
        let q = horseshoe_upwash(a, b, [-1.0, -0.2, -0.1]);
        assert!((p - q).abs() < 1e-15, "{p} {q}");
        // Far ahead the bound leg gives Γ b/(4π x²) and the trailing legs
        // take half of it back: Γ b/(8π x²) for |x| ≫ b.
        let x = 1e3;
        let w = horseshoe_upwash(a, b, [-x, 0.0, 0.0]);
        assert!((w / (1.0 / (8.0 * PI * x * x)) - 1.0).abs() < 1e-5, "{w}");
    }

    #[test]
    fn image_lifting_line_yaw_tends_to_free_air() {
        for ar in [6.0, 10.0] {
            // α 1 plus an antisymmetric twist: yaw from the cross terms.
            let twist = |eta: f64| 1.0 + 0.3 * eta;
            let got = image_lifting_line_yawing_moment(|_| 1.0, ar, 1e4, -1.0, twist, 400);
            let want = lifting_line_yawing_moment(|_| 1.0, ar, twist, 60);
            assert!((got / want - 1.0).abs() < 3e-3, "{ar}: {got} {want}");
            // A symmetric load does not yaw; the ground cuts the yaw.
            let sym = image_lifting_line_yawing_moment(|_| 1.0, ar, 0.1, -1.0, |_| 1.0, 400);
            assert!(sym.abs() < 1e-14, "{sym}");
            let near = image_lifting_line_yawing_moment(|_| 1.0, ar, 0.1, -1.0, twist, 400);
            assert!(
                near.abs() < 0.95 * got.abs() && near * got > 0.0,
                "{near} {got}"
            );
        }
    }

    #[test]
    fn ground_flat_plate_2d_second_order_matches_lift() {
        for h in [0.1, 0.25, 1.0, 4.0] {
            for n in [1, 8, 40] {
                let (_, _, claa) = ground_flat_plate_2d(h, n);
                let (c2, m2) = ground_flat_plate_2d_second_order(h, n);
                assert!((c2 / claa - 1.0).abs() < 1e-12, "{h} {n}: {c2} {claa}");
                if n == 1 {
                    // One vortex at c/4: no moment about c/4.
                    assert!(m2.abs() < 1e-15, "{m2}");
                }
            }
        }
        // Far away a single image at 2h: cl_aa -> -cl_a^2/(8 pi h).
        let (cla, _, _) = ground_flat_plate_2d(50.0, 40);
        let (c2, _) = ground_flat_plate_2d_second_order(50.0, 40);
        let want = -cla * cla / (8.0 * PI * 50.0);
        assert!((c2 / want - 1.0).abs() < 1e-3, "{c2} {want}");
    }

    #[test]
    fn plate_flap_2d_limits() {
        let gains = [0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 1.0, 1.0];
        for image in [None, Some((-0.1, -1.0)), Some((0.5, 1.0))] {
            // Undeflected: the flat plate of plate_normals_2d.
            for al in [-0.1, 0.05] {
                let a = plate_flap_2d(&gains, 0.0, al, image);
                let b = plate_normals_2d(&[0.0; 8], al, image);
                assert!((a / b - 1.0).abs() < 1e-12, "{image:?} {al}");
            }
            // Small deflections: the geometric deflection's slope.
            let t = 1e-6;
            let geo = |d: f64| {
                let delta: Vec<f64> = gains.iter().map(|g| g * d).collect();
                plate_normals_2d(&delta, 0.0, image)
            };
            let s1 = (plate_flap_2d(&gains, t, 0.0, image) - plate_flap_2d(&gains, -t, 0.0, image))
                / (2.0 * t);
            let s2 = (geo(t) - geo(-t)) / (2.0 * t);
            assert!((s1 / s2 - 1.0).abs() < 1e-8, "{image:?} {s1} {s2}");
        }
        // Free air at α = 0: exactly linear in δ.
        let (a, b) = (
            plate_flap_2d(&gains, 0.02, 0.0, None),
            plate_flap_2d(&gains, 0.2, 0.0, None),
        );
        assert!((b / a - 10.0).abs() < 1e-12, "{a} {b}");
    }

    #[test]
    fn plate_normals_2d_limits() {
        for n in [1, 4, 8] {
            for h in [0.1, 0.5] {
                for th in [-0.2, 0.03] {
                    let one = plate_normals_2d(&vec![th; n], 0.0, Some((-h, -1.0)));
                    let many = plates_incidence_2d(&[(0.0, 0.0, th)], Some((-h, -1.0)), n)[0];
                    assert!((one / many - 1.0).abs() < 1e-12, "{n} {h} {th}");
                }
            }
            // Free air: a flat plate at α has cl = 2π sin α (the lumped
            // plate's exact 2π, the stream turned exactly); the same
            // incidence instead of α gives 2π tan θ.
            for al in [-0.3, 0.1] {
                let cl = plate_normals_2d(&vec![0.0; n], al, None);
                assert!(
                    (cl / (2.0 * PI * al.sin()) - 1.0).abs() < 1e-12,
                    "{n} {al} {cl}"
                );
            }
        }
    }

    #[test]
    fn plates_incidence_2d_limits() {
        // One plate in free air: the turned normal gives w = −tan θ, and
        // the lumped vortices give 2π for any n.
        for n in [1, 4, 16] {
            for th in [-0.3, 0.02, 0.5] {
                let cl = plates_incidence_2d(&[(0.0, 0.0, th)], None, n)[0];
                let want = 2.0 * PI * f64::tan(th);
                assert!((cl / want - 1.0).abs() < 1e-12, "{n} {th} {cl}");
            }
        }
        // Small angles: the slopes of ground_flat_plate_2d and of
        // plates_with_image_2d (central differences, θ = 1e-5).
        let t = 1e-5;
        for h in [0.1, 0.5, 2.0] {
            for n in [1, 8] {
                let at = |th: f64| plates_incidence_2d(&[(0.0, 0.0, th)], Some((-h, -1.0)), n)[0];
                let slope = (at(t) - at(-t)) / (2.0 * t);
                let (want, _, _) = ground_flat_plate_2d(h, n);
                assert!((slope / want - 1.0).abs() < 1e-8, "{h} {n} {slope} {want}");
                let pl = [(0.0, 0.0), (0.4, 1.1)];
                let both = |th: f64| {
                    plates_incidence_2d(&[(0.0, 0.0, th), (0.4, 1.1, th)], Some((-h, 1.0)), n)
                };
                let (p, m) = (both(t), both(-t));
                for (k, (cl, _)) in plates_with_image_2d(&pl, Some((-h, 1.0)), n)
                    .iter()
                    .enumerate()
                {
                    let slope = (p[k] - m[k]) / (2.0 * t);
                    assert!((slope / cl - 1.0).abs() < 1e-8, "{h} {n} {k} {slope} {cl}");
                }
            }
        }
    }

    #[test]
    fn free_surface_lifting_line_limits() {
        let ellipse = |eta: f64| (1.0 - eta * eta).max(0.0).sqrt();
        for ar in [4.0, 8.0] {
            // Far from the surface: the free-air lifting line, as over the
            // ground.
            let far = free_surface_lifting_line_loads(ellipse, ar, 1e4, |_| 1.0, 400);
            let gfar = ground_lifting_line_loads(ellipse, ar, 1e4, |_| 1.0, 400);
            assert!(
                (far.0 / gfar.0 - 1.0).abs() < 1e-6,
                "{ar}: {far:?} {gfar:?}"
            );
            assert!(
                (far.2 / gfar.2 - 1.0).abs() < 1e-5,
                "{ar}: {far:?} {gfar:?}"
            );
            // Near it: less lift and more induced drag at a given lift,
            // the opposite of the ground.
            let mut last = far.0;
            for hb in [1.0, 0.3, 0.1, 0.03] {
                let (cl, _, cdi) = free_surface_lifting_line_loads(ellipse, ar, hb, |_| 1.0, 400);
                let (gcl, _, gcdi) = ground_lifting_line_loads(ellipse, ar, hb, |_| 1.0, 400);
                assert!(cl < last && gcl > far.0, "{ar} {hb}: {cl} {last} {gcl}");
                last = cl;
                let k = |cl: f64, cdi: f64| cdi / (cl * cl) * (PI * ar);
                assert!(k(cl, cdi) > 1.0 && k(gcl, gcdi) < 1.0, "{ar} {hb}");
            }
        }
    }

    #[test]
    fn ground_flat_plate_2d_limits() {
        // Free air: the lumped-vortex plate is exact for any n.
        for n in [1, 7, 50] {
            let (cl, cm, _) = ground_flat_plate_2d(1e9, n);
            assert!((cl / (2.0 * PI) - 1.0).abs() < 1e-12, "{n}: {cl}");
            assert!(cm.abs() < 1e-12, "{n}: {cm}");
        }
        // Converged in n, lift rising and the load moving aft near the ground.
        let mut last = 2.0 * PI;
        for h in [2.0, 1.0, 0.5, 0.25, 0.1] {
            let (cl, cm, claa) = ground_flat_plate_2d(h, 400);
            let (cl2, cm2, claa2) = ground_flat_plate_2d(h, 200);
            assert!(
                (cl2 / cl - 1.0).abs() < 1e-4 && (cm2 / cm - 1.0).abs() < 1e-3,
                "{h}"
            );
            assert!(
                (claa2 / claa - 1.0).abs() < 1e-3 && claa < 0.0,
                "{h}: {claa}"
            );
            assert!(cl > last && cm < 0.0, "{h}: {cl} {cm}");
            last = cl;
        }
        // Far away the second-order lift is one image vortex's.
        let (cl, _, claa) = ground_flat_plate_2d(50.0, 100);
        let point = -cl * cl / (8.0 * PI * 50.0);
        assert!((claa / point - 1.0).abs() < 1e-3, "{claa} vs {point}");
    }

    #[test]
    fn channel_flat_plate_2d_limits() {
        // A tall tunnel is free air.
        let (cl, cm) = channel_flat_plate_2d(1e6, 20, 50);
        assert!(
            (cl / (2.0 * PI) - 1.0).abs() < 1e-9 && cm.abs() < 1e-9,
            "{cl} {cm}"
        );
        // Twice Glauert's sigma for a small chord; converged in n and k_max.
        for c_h in [0.05, 0.1, 0.2] {
            let (cl, _) = channel_flat_plate_2d(1.0 / c_h, 200, 400);
            let (cl2, _) = channel_flat_plate_2d(1.0 / c_h, 100, 200);
            assert!((cl2 / cl - 1.0).abs() < 1e-5, "{c_h}: {cl} {cl2}");
            let sigma = PI * PI / 48.0 * c_h * c_h;
            let gain = cl / (2.0 * PI) - 1.0;
            assert!(
                (gain / (2.0 * sigma) - 1.0).abs() < 0.02,
                "{c_h}: {gain} vs {sigma}"
            );
        }
    }

    #[test]
    fn free_surface_flat_plate_2d_limits() {
        let (cl, cm, _) = free_surface_flat_plate_2d(1e9, 9);
        assert!((cl / (2.0 * PI) - 1.0).abs() < 1e-12 && cm.abs() < 1e-12);
        // Lift falling towards the surface, load moving forward.
        let mut last = 2.0 * PI;
        for h in [2.0, 1.0, 0.5, 0.25] {
            let (cl, cm, claa) = free_surface_flat_plate_2d(h, 400);
            let (cl2, cm2, _) = free_surface_flat_plate_2d(h, 200);
            assert!(
                (cl2 / cl - 1.0).abs() < 1e-4 && (cm2 / cm - 1.0).abs() < 1e-3,
                "{h}"
            );
            assert!(cl < last && cm > 0.0 && claa > 0.0, "{h}: {cl} {cm} {claa}");
            last = cl;
        }
        let (cl, _, claa) = free_surface_flat_plate_2d(50.0, 100);
        let point = cl * cl / (8.0 * PI * 50.0);
        assert!((claa / point - 1.0).abs() < 1e-3, "{claa} vs {point}");
    }

    #[test]
    fn floor_and_surface_is_a_tunnel_of_twice_the_depth() {
        // s(k) = +, -, -, +, +, - for k = 1..6.
        for h in [2.0, 3.0, 5.0] {
            let (cl, cm) = floor_and_surface_flat_plate_2d(h, 60, 400);
            let (cl2, cm2) = channel_flat_plate_2d(2.0 * h, 60, 200);
            assert!((cl / cl2 - 1.0).abs() < 1e-12, "{h}: {cl} {cl2}");
            assert!((cm / cm2 - 1.0).abs() < 1e-10, "{h}: {cm} {cm2}");
            // Far weaker than a closed tunnel of depth H.
            let (clh, _) = channel_flat_plate_2d(h, 60, 400);
            assert!(
                cl / (2.0 * PI) - 1.0 < 0.3 * (clh / (2.0 * PI) - 1.0),
                "{h}"
            );
        }
    }

    #[test]
    fn plates_flat_2d_limits() {
        // One plate under a surface at depth h = the image-pair formula.
        for h in [0.5, 1.0, 3.0] {
            let r = plates_flat_2d(&[(0.0, 0.0)], Some(h), 40);
            let (cl, cm, _) = free_surface_flat_plate_2d(h, 40);
            assert!(close(r[0].0, cl, 1e-12) && close(r[0].1, cm, 1e-10), "{h}");
        }
        // Free air: exactly 2 pi and 0 for one plate; two far plates tend to it.
        let r = plates_flat_2d(&[(0.0, 0.0)], None, 7);
        assert!(close(r[0].0, 2.0 * PI, 1e-12) && r[0].1.abs() < 1e-12);
        let r = plates_flat_2d(&[(0.0, 0.0), (0.0, -1e4)], None, 8);
        assert!(close(r[0].0, 2.0 * PI, 1e-6) && close(r[1].0, 2.0 * PI, 1e-6));
        // An unstaggered biplane in free air: the plates share the load equally
        // and each lifts less than alone.
        let r = plates_flat_2d(&[(0.0, 0.0), (0.0, -1.0)], None, 40);
        assert!(close(r[0].0, r[1].0, 1e-12) && r[0].0 < 2.0 * PI);
        // A same-sign image is a second plate in the mirror's place (a
        // horizontal mirror keeps x, so both carry the same load).
        let a = plates_flat_2d(&[(0.0, 0.0)], Some(0.75), 20);
        let b = plates_flat_2d(&[(0.0, 0.0), (0.0, 1.5)], None, 20);
        assert!(close(a[0].0, b[0].0, 1e-12) && close(a[0].0, b[1].0, 1e-12));
        assert!(close(a[0].1, b[0].1, 1e-10), "{a:?} {b:?}");
    }

    #[test]
    fn plates_with_ground_image() {
        for h in [0.25, 1.0, 4.0] {
            let r = plates_with_image_2d(&[(0.0, h)], Some((0.0, -1.0)), 40);
            let (cl, cm, _) = ground_flat_plate_2d(h, 40);
            assert!(close(r[0].0, cl, 1e-12) && close(r[0].1, cm, 1e-10), "{h}");
        }
        // The ground raises the lift; a surface at the same distance cuts it.
        let a = plates_with_image_2d(&[(0.0, 0.5)], Some((0.0, -1.0)), 20);
        let b = plates_flat_2d(&[(0.0, 0.5)], Some(0.0), 20);
        assert!(a[0].0 > 2.0 * PI && b[0].0 < 2.0 * PI);
    }

    #[test]
    fn weissinger_tends_to_two_dimensions() {
        // A long unswept wing: the middle carries the 2D Γ = π c sin(α)
        // per unit speed (lumped vortex at c/4, tangency at 3c/4).
        let g = weissinger_circulation(200.0, 1.0, 0.0, 1.0, 400);
        // About 1/AR short (AR 400): 0.25%.
        assert!((g[0] / PI - 1.0).abs() < 5e-3, "{}", g[0] / PI);
        // Taper keeps the root strip below a wider wing's.
        let t = weissinger_circulation(1.0, 0.5, 0.0, 0.2, 16);
        let r = weissinger_circulation(1.0, 0.5, 0.0, 0.5, 16);
        assert!(t[0] < r[0] && t[15] < r[15]);
    }

    #[test]
    fn tunnel_limit_recovers_a_known_expansion() {
        let f = |n: f64| 2.5 - 0.3 / n - 0.07 * n.ln() / (n * n) + 0.2 / (n * n);
        let pts: Vec<(u32, f64)> = [8u32, 16, 32, 64, 128]
            .iter()
            .map(|&n| (n, f(f64::from(n))))
            .collect();
        let (l, r) = tunnel_limit(&pts);
        assert!((l - 2.5).abs() < 1e-12 && r < 1e-11, "{l} {r}");
        let (_, r4) = tunnel_limit(&pts[1..]);
        assert!(r4.is_nan());
        // A cubic term shows in the residual.
        let g = |n: f64| f(n) + 3.0 / (n * n * n);
        let pts: Vec<(u32, f64)> = [8u32, 16, 32, 64, 128]
            .iter()
            .map(|&n| (n, g(f64::from(n))))
            .collect();
        let (l, r) = tunnel_limit(&pts);
        assert!((l - 2.5).abs() > 1e-7 && r > 1e-7, "{l} {r}");
    }
}
