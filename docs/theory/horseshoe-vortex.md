# The horseshoe vortex and the Biot-Savart law

AVL represents each lifting panel by a horseshoe vortex: a bound vortex across the panel and two trailing vortices that run straight downstream to infinity. Its kernel `VORVELC` is the textbook Biot-Savart law for those three straight lines, with two additions: a small vortex core that removes the singularity on the lines, and the Prandtl-Glauert stretch for compressibility. VOLAR's port matches the textbook formula to 4e-14 once AVL's rounded 1/(4π) is taken out.

## In short

A spinning line of air (a vortex) makes the air around it move, faster when you are closer. The Biot-Savart law gives that speed for any straight piece of vortex. A wing is modelled as a grid of horseshoe-shaped vortices; adding up the speed each one causes at every panel is the first step of the whole solver. VOLAR's tests check this step against the textbook formula, against the flat 2-D vortex it must turn into for a very long line, against the far field of a small vortex ring, and against the symmetries the physics must have.

## Theory

Velocity of a straight vortex segment from a to b with circulation Γ at a point p (Katz and Plotkin [1], section 10.4.5):

```text
V = Γ / (4π) · (r1 × r2) / |r1 × r2|² · r0 · (r1/|r1| − r2/|r2|)
r0 = b − a,   r1 = p − a,   r2 = p − b
```

Semi-infinite line from a along the unit vector e (the same law with the far end at infinity):

```text
|V| = Γ / (4π h) · (1 + cos θ1),   h = |e × (p − a)|,   cos θ1 = e · (p − a) / |p − a|
```

A horseshoe is the sum of three lines: from +∞ to a, from a to b, and from b to +∞ (Katz and Plotkin [1], chapter 12). Limits used as checks:

- A very long segment gives the 2-D point vortex, Γ / (2π h) (Anderson [2], section 3.14). For a segment of half-length L seen from its middle the relative error is −h²/(2L²) + O(h⁴/L⁴).
- A small closed vortex ring of area S is a doublet of moment Γ·S along its normal; far away V = (3(m·r̂)r̂ − m) / (4π r³) (Katz and Plotkin [1], section 10.4).
- The induced field has zero divergence and zero curl away from the lines.

Vortex core: Leishman's form of the Scully (Burnham-Hallock) core (Leishman [3]; also the n = 2 member of Vatistas' family) replaces the tangential speed Γ/(2π r) by

```text
V_θ = Γ / (2π) · r / sqrt(r⁴ + rcore⁴)
```

which is finite on the line and returns to Γ/(2π r) with relative error about rcore⁴ / (2 r⁴) away from it.

Compressibility (Prandtl-Glauert, Anderson [2], chapter 11): with β = sqrt(1 − M²), the subsonic linearised flow is the incompressible flow in coordinates (x/β, y, z), with the x velocity divided by β.

## How AVL does it

All in `aic.f` [4]:

- `VORVELC` (line 508) computes the velocity of one horseshoe of unit circulation; its header (lines 511 to 516) names the Leishman core model.
- Prandtl-Glauert coordinates: x distances divided by `BETA` (line 526); the x velocity is divided by `BETA` again at the end (line 605).
- Bound leg (line 548): the segment formula, rewritten with the core as `T = ((BSQ−ADB)/(BSQ²+RCORE⁴)^¼ + (ASQ−ADB)/(ASQ²+RCORE⁴)^¼) / sqrt(AXBSQ² + ALSQ²·RCORE⁴)` (line 565). With `RCORE = 0` this is exactly the textbook expression.
- Trailing legs: `T = −(1 − ADX/AMAG) / sqrt(RSQ² + RCORE⁴)` for the leg from a (line 584) and the opposite sign for the leg from b (line 599); `1 − ADX/AMAG` is the textbook `1 + cos θ1`, written with a = (end − p).
- 1/(4π) is the constant `PI4INV = 0.079577472` (line 523).
- `VVOR` (line 22) calls `VORVELC` for every control point and vortex. It always uses a core: `RCORE = 0.0001·DSYZ`, a ten-thousandth of the vortex's spanwise width (line 99), or `MAX(VRCOREC·chord, VRCOREW·DSYZ)` between different components (line 103), with defaults VRCOREC = 0 and VRCOREW = 2 from the CORE keyword. Image vortices for Y symmetry are traversed from b′ to a′ (lines 138 to 140), which mirrors the velocity.

## In VOLAR

- [`volar_aero::vortex::vorvelc`](../../crates/volar-aero/src/vortex.rs): the port of `VORVELC`, bit-identical to AVL on the probe data, keeping `PI4INV`.
- [`volar_aero::influence::vvor`](../../crates/volar-aero/src/influence.rs): the port of `VVOR`.
- [`volar_theory::analytic`](../../crates/volar-theory/src/analytic.rs): the textbook formulas above, written independently of the port.

## Checks

All in [`crates/volar-theory/tests/kernel.rs`](../../crates/volar-theory/tests/kernel.rs):

- K1 (T401): `vorvelc` against the closed-form horseshoe on 1000 random cases, with the bound leg on and off: within 1e-12 of the legs' summed speed (worst 4e-14) after dividing out AVL's constant. A second test pins that the only remaining difference is that constant.
- K2 (T402): the bound leg tends to the 2-D vortex, following the finite-segment value to 1e-13 and the −h²/(2L²) error term, for L/h from 10 to 1e5.
- K3 (T403): a square ring from two horseshoes matches the doublet far field, with error equal to the (s/r)² multipole term (coefficient 0.5 on the axis, 0.375 in the plane); divergence and curl below 1e-10 of the gradient scale at 200 points.
- K4 (T404): property tests (500 cases each, any Mach and core): swapping the ends reverses the velocity, mirror images mirror it, scaling all lengths by k scales it by 1/k, translation changes nothing, and the field at β is the stretched incompressible field.
- Not yet checked against theory: the core model's shape (planned with the solver checks; the core only matters within a few core radii of a line).

## Differences found

1. AVL's 1/(4π) is `PI4INV = 0.079577472` (`aic.f` line 523), the true value rounded to 9 digits: every induced velocity in AVL is 5.7e-9 too large in relative terms. This is far below any physical tolerance, and VOLAR keeps it so its numbers match AVL; T401's test pins it.
2. AVL never uses the pure Biot-Savart law inside `VVOR`: the smallest core it applies is 1e-4 of the vortex's spanwise width (line 99). At one panel width from a line this changes the speed by about 5e-17 relative, so it has no visible effect, but it means "no core" never happens in a real AVL run.
3. Near-cancellation: far upstream, the trailing-leg factor `1 − ADX/AMAG` subtracts two nearly equal numbers, so the relative accuracy of the velocity there falls as the distance squared. This is a round-off property of the formula, not an error; T403 records where it shows (1000 ring sizes upstream in the ring's plane).

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., McGraw-Hill, 2017.
3. J. G. Leishman, *Principles of Helicopter Aerodynamics*, 2nd ed., Cambridge University Press, 2006 (vortex core models).
4. AVL 3.52 source: [`aic.f`](../../reference/avl-3.52/src/aic.f); documentation of the CORE keyword: [`avl_doc-AVL350-04242025.txt`](../../reference/avl-3.52/avl_doc-AVL350-04242025.txt), lines 334 to 341.
