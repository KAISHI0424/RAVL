# Induced drag: Trefftz plane and near field

AVL reports induced drag twice: from the forces on the bound vortices (the near field, `CDind`) and from the kinetic energy of the wake's crossflow far downstream (the Trefftz plane, `CDff`, with the span efficiency `e`). This page explains both, checks them against Munk's minimum-drag theorem, and records two lattice effects. The result to take away: on coarse meshes the Trefftz-plane `e` of an elliptic wing comes out above 1, which no planar wing can reach; that excess is discretization error and halves with each doubling of the strips.

## In short

A wing that makes lift leaves a pair of swirling tip vortices behind it, and the energy in that swirl is the induced drag. You can measure it on the wing (add up the forces on each vortex) or far behind it (add up the swirl's energy). Theory says an elliptically loaded wing has the least induced drag for its span, with span efficiency `e = 1`. AVL's lattice gives a little more than 1 on a coarse mesh, which is a sign of the mesh, not of a better wing.

## Theory

Induced drag from the Trefftz plane (Katz and Plotkin [1], section 8.3; Anderson [2], chapter 5): far downstream the wake is a sheet of trailing vorticity `γ(s) = −dΓ/ds` along its trace, and

```text
Di = ½ ρ ∮ Γ (∂φ/∂n) ds = −½ ρ ∫ Γ w_n ds,      L = ρ V ∫ Γ dy
CDi = CL² / (π AR e),                           AR = b² / S
```

AVL prints CLff, CDff, CYff and e for the Trefftz plane and counts the side
force in e: CDff = (CLff² + CYff²) / (π AR e), with AR = Bref² / Sref
(atpforc.f, TPFORC); without sideslip CYff is 0 and this is the line above.

Munk's theorem (Munk [3]): of all planar loadings of span `b` with a given lift, the elliptic one (constant downwash) has the least induced drag, so `e ≤ 1` for any flat wing, with equality for the ellipse. The near field gives the same drag in the limit of a fine lattice: the Kutta-Joukowski force on each bound vortex, `F = ρ Γ (V + v) × l`, has a streamwise part from the induced velocity `v`.

![Span efficiency of the AR 8 elliptic wing against the mesh](induced-drag.svg)

The plot shows VOLAR's AR 8 elliptic test wing (`volar_theory::wings::EllipticWing`, one strip per section interval, 4 chordwise vortices, α = 0.05 rad) from 4 to 128 section intervals per half wing. Every point is a fresh VOLAR solve. The Trefftz-plane `e` falls from 1.162 to 1.0035, about halving with each doubling of the strips. The near-field `e` stays 0.6% above it on every mesh: the elliptic wing's chordwise vortex lines off the quarter chord are swept, and the near field misses part of their drag (see below).

## How AVL does it

- Documentation: "The alternative Trefftz-Plane drag coefficient CDi is calculated from the wake trace in the Y-Z plane far downstream. This is generally more reliable than the CD obtained from surface force integration, and is the appropriate wind-axes induced drag for performance prediction" (documentation [4], lines 1742 to 1745). The span efficiency is `e = (CL² + CY²)/(π A CDi)`, `A = Bref²/Sref`, with `2 Sref` for y-image cases (lines 1747 to 1753).
- `atpforc.f` `TPFORC` (line 22) projects each strip's trailing legs onto the Trefftz plane, takes the crossflow velocity at each strip centre from all the 2D point vortices of the trace and their images (loops 30 and 40, up to line 280), and sums `CLFF += 2 Γ Δy/Sref` and `CDFF += Γ (Δz v_y − Δy v_z)/Sref` per strip (lines 293 and 295); the factor 2 for a y-image case is on lines 326 to 328 and `SPANEF` on line 365.
- `aero.f` `SFFORC` (line 180) gives the near field: each bound leg's force coefficient is `2 Γ (V_eff × l)` (lines 459 to 474), with `V_eff` the free stream, rotation and induced velocity at the leg's midpoint.

## In VOLAR

- [`volar_aero::tpforc`](../../crates/volar-aero/src/tpforc.rs): `trefftz_trace`, `trace_velocities` and `far_field`, the bit-for-bit port of `TPFORC` (`Solution::far_field` holds `CLff`, `CDff`, `e`).
- [`volar_aero::sfforc`](../../crates/volar-aero/src/sfforc.rs): `vortex_force`, `vortex_forces`, `strip_forces` and `surface_loads`, the port of `SFFORC` (`Solution::totals` holds the near-field `CL`, `CD`).
- [`volar_theory::analytic::trefftz_optimum_efficiency`](../../crates/volar-theory/src/analytic.rs): the optimum (minimum-drag) `e` of a nonplanar trace by a discrete Trefftz-plane method, used for the winglet check.
- [`volar_theory::plots`](../../crates/volar-theory/src/plots.rs) (`induced_rows`, `elliptic_efficiencies`, `induced_svg`) and the `theory-plots` binary write the plot above.

## Checks

- `crates/volar-theory/tests/near_field_drag.rs` (T470): the near-field force along the body axis (to 1e-10), no planform gap on the rectangle or with one vortex on a straight quarter-chord line, and the gap on swept, tapered and elliptic planforms against the chordwise vortices.
- `crates/volar-theory/tests/trailing_leg_forces.rs` (T471): pins the `LTRFORCE` code in `aero.f`, `aoper.f` and `avl.f` that shows the trailing-leg option adds no lift or drag.
- `crates/volar-theory/tests/induced_drag_plot.rs` (T414): the committed plot is what `theory-plots` writes and its points equal fresh solves; the Trefftz excess `e − 1` is positive and shrinks by a factor 0.4 to 0.55 per doubling (1.1623 at 4 intervals, 1.0035 at 128, to 1e-4); `e` does not depend on α (to 1e-6 from 0.01 to 0.2 rad); the near-field gap follows the chordwise vortices.
- `slow_refinement.rs` (T409, nightly): the same wing refined to 256 intervals, `e` to within 1.1e-3 of 1.
- `elliptic_wing.rs` (T123), `strip_loads.rs` (T719): the elliptic wing's geometry and its strip loads against the elliptic load (0.7% to 5.5%).
- `drag_polar.rs` (T428), `ground_drag.rs` (T459), `free_surface.rs` (T436), `biplane.rs` (T435), `winglets.rs` (T440): induced drag against lifting-line, biplane and nonplanar-optimum theory.

## Differences found

- Coarse-mesh span efficiency above Munk's bound (T409, T719): the Trefftz sum over a lattice of `n` strips overestimates `e` by about `0.65/n` on the coarse elliptic wing (1.081 at 8 intervals) and `0.45/n` at 128 intervals. This is discretization error that VOLAR shares with AVL (TPFORC is ported bit for bit), not a loading better than the ellipse.
- Near field below the Trefftz plane (T414, explained by T470). Two parts:
  - The α part is exact: AVL's wake leaves along the body x axis, so the near-field induced force points along body x. `CD_near = CD_ff cos α` and `CL_near = CL_ff − CD_ff sin α` hold on a rectangular wing to 1e-10, apart from a constant 5.7e-9 in the drag (AVL's truncated `1/(4π)` in the near-field kernel, found in T401).
  - The planform part comes from swept bound legs. It is zero on a rectangular wing for any number of chordwise vortices, and with one chordwise vortex on any wing whose quarter-chord line is straight. Otherwise the near field misses drag, roughly in proportion to the chordwise spacing: on a 30° swept wing 7.0%, 3.8%, 2.1% and 1.4% for 1, 2, 4 and 8 chordwise vortices; on the elliptic wing 1.2% down to 0.33% for 2 to 16 (cosine spacing; equal spacing keeps more). A swept bound leg's Kutta-Joukowski force leaves out what the chordwise legs of a finer lattice would carry. The Trefftz plane has neither error, which is why AVL's documentation recommends it for induced drag.
  - AVL's optional trailing-leg forces (OPER `O` menu, item `T`, `LTRFORCE`, off by default; in VOLAR since T991) cannot close the gap: they take the on-surface trailing legs along x with the free stream plus rotation only, which gives a sideways force and no lift or drag (T471).

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., McGraw-Hill, 2017.
3. M. M. Munk, "The minimum induced drag of aerofoils", NACA Report 121, 1921.
4. M. Drela and H. Youngren, AVL 3.52 documentation, `reference/avl-3.52/avl_doc-AVL350-04242025.txt`.
5. AVL 3.52 source, `reference/avl-3.52/src/atpforc.f` (TPFORC) and `aero.f` (SFFORC).
