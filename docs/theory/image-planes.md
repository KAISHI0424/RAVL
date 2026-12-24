# Image planes and ground effect

AVL can reflect the whole configuration in two planes: the x-z plane `y = Ysym` (`iYsym`) and the x-y plane `z = Zsym` (`iZsym`). Each reflection adds an image of every horseshoe vortex, with the same circulation (a solid wall) or the opposite one (a constant-pressure plane). This gives a half-model on a symmetry plane, ground effect, a free surface, or a wind-tunnel wall at no extra unknowns. The result to take away: the images are exact. An explicit mirror wing gives the same loads to round-off, provided it is in the same `COMPONENT`. The ground-effect results then follow the method of images closely, apart from the chordwise effects that lifting-line models leave out, which dominate when the clearance is below a chord.

## In short

A wall in a flow can be replaced by a "mirror" copy of the wing on its far side: the pair makes the flow tangent to the wall by symmetry. A solid wall (the ground, or the centre plane of a symmetric aircraft) uses a mirror wing that lifts the other way. A free surface uses one that lifts the same way. AVL adds these mirror vortices for you. Near the ground a wing gets more lift and less induced drag; near a free surface it gets less lift and more drag. The plot below shows the lattice against a classic textbook formula for the ground case.

## Theory

The method of images for potential flow (Katz and Plotkin [1], sections 3.11 and 5.6; Milne-Thomson [2], chapter 8). A vortex of circulation `Γ` at height `h` above a solid plane has an image `−Γ` at depth `h` below it; a constant-pressure plane (a free surface at infinite Froude number, or an open-jet boundary) has an image `+Γ` (Newman [3], section 6.18):

```text
plane at z = Zsym:   image of a point (x, y, z) is (x, y, 2 Zsym − z)
solid wall:          image circulation −Γ   (iZsym = +1)
constant pressure:   image circulation +Γ   (iZsym = −1)
```

For a wing over the ground the far wake and its image form a biplane of gap `2h`, which gives Wieselsberger's induced-drag factor for small `h/b` (McCormick [4], chapter 9):

```text
CDi/CL² (ground) / CDi/CL² (free air) = 1 − σ,   σ = (1 − 1.32 h/b) / (1.05 + 7.4 h/b)
```

Under a free surface the image has the same sign, and Prandtl's biplane factor gives `1 + σ(2h/b)` instead. In two dimensions a plate between walls or above the ground is a lumped-vortex plate with a row of image vortices (Katz and Plotkin [1], section 5.4); VOLAR's checks use that as their 2D reference.

Near a plane the force is not linear in α. AVL's Kutta-Joukowski force uses the local velocity at each bound vortex, and the image vortices change its streamwise part in proportion to the circulation. For a 2D plate of lumped vortices `Γ_i` with image streamwise velocities `u_i` (per unit α and V) this gives `cl ≈ cl_α α + cl_αα α²` with `cl_αα = 2 Σ Γ_i u_i`. An image below the plate with the opposite circulation (the ground) slows the flow, and so does an image above it with the same circulation (a hydrofoil under a free surface): `cl_αα < 0` in both cases. Far from the plane `cl_αα → ∓cl_α²/(8π h/c)`.

![Lift and induced drag of an AR 6 wing over the ground, against Wieselsberger](ground-effect.svg)

The plot shows the T417 wing (flat rectangle, aspect ratio 6, 2° incidence, 8 chordwise by 16 spanwise vortices per half) at heights `h/b` 0.1 to 1.5 above an `iZsym = 1` plane, as ratios to the same wing in free air. Every point is a fresh VOLAR solve. The dashed line is Wieselsberger's `1 − σ`, which is meant for small heights: it crosses 1 near `h/b` 0.7 and predicts more drag than in free air above that, which the lattice does not.

## How AVL does it

- Documentation: the header's third line is `iYsym iZsym Zsym` (documentation [5], line 283). `iYsym = 1` makes the case symmetric about `Y = 0` with the x-z plane a solid wall, `−1` antisymmetric with the plane at constant `Cp`, `0` no symmetry (lines 292 to 294); `iZsym` does the same about `Z = Zsym` (lines 296 to 298). "Ground effect is simulated with iZsym = 1, and Zsym = location of ground" (line 318). Forces are not calculated on the image surfaces (line 320).
- `aic.f` `VVOR` (line 22) adds the images for every vortex `J` seen from a point `I`: the y-image (lines 124 to 151), endpoints `YOFF − y` with `YOFF = 2 Ysym` (line 112) and the two ends swapped so the image circulates the other way, weighted by `FYSYM = iYsym` (line 77); the z-image (lines 153 to 162), endpoints `ZOFF − z`, weighted by `FZSYM = iZsym`; and the y-z image (lines 165 to 177), weighted by both. The sign of `iYsym`/`iZsym` is the image's circulation factor, so `−1` gives the same-sign (constant-pressure) image.
- The vortex core (lines 96 to 106): every vortex gets `RCORE = 0.0001 DSYZ`, but a vortex seen from a control point of another `COMPONENT` gets `MAX(VRCOREC·chord, VRCOREW·width)`. The images reuse the real vortex's core, so they always behave as same-component vortices.
- The y-image bound leg whose midpoint is the field point itself is left out (lines 128 to 135), as the real vortex's own bound leg is.

## In VOLAR

- [`volar_aero::influence::vvor`](../../crates/volar-aero/src/influence.rs) and `vvor_par`: the port of `VVOR`, with [`ImagePlanes`](../../crates/volar-aero/src/influence.rs) holding `iYsym`, `Ysym`, `iZsym`, `Zsym` and [`CoreSize`](../../crates/volar-aero/src/influence.rs) the core fractions.
- The same images enter the Trefftz-plane forces ([`volar_aero::tpforc`](../../crates/volar-aero/src/tpforc.rs)) and the body sources ([`volar_aero::body`](../../crates/volar-aero/src/body.rs)).
- [`volar_theory::plots`](../../crates/volar-theory/src/plots.rs) (`ground_rows`, `ground_svg`) and the `theory-plots` binary write the plot above. The 2D image references are [`volar_theory::analytic`](../../crates/volar-theory/src/analytic.rs) `ground_flat_plate_2d`, `free_surface_flat_plate_2d`, `channel_flat_plate_2d` and `floor_and_surface_flat_plate_2d`. The 3D image lifting lines are `ground_lifting_line_loads` (opposite-sign images) and `free_surface_lifting_line_loads` (same-sign images).

## Checks

- `crates/volar-theory/tests/image_planes_plot.rs` (T420): the committed plot is what `theory-plots` writes; every plotted point equals a fresh solve to the SVG's 0.0005-pixel rounding; the dashed curve is Wieselsberger's formula.
- `ground_effect.rs` (T417): the z-image equals an explicit mirror wing in the same component to 1e-12 of the peak strip load; Wieselsberger's factor within 4.0%, 2.0%, 0.6%, 1.9% at `h/b` 0.1, 0.2, 0.3, 0.5.
- `free_surface.rs` (T436): `iZsym = −1` against the biplane factor `1 + σ`, within 0.7% at every height.
- `ground_pitch.rs`, `ground_roll.rs`, `ground_dihedral.rs`, `ground_downwash.rs`, `ground_drag.rs` (T455 to T459): ground effect on `CL_α`, `Cm_q`, `Cl_p`, `Cl_β`, the tail's downwash and the induced drag, against an image lifting line; within 0.3% to 5% from `h/b` 0.25 up.
- `chord_ground.rs` (T2030): flat rectangular wings of aspect ratio 1 to 8 at `h/c` 0.1 to 1. The 2D plate in ground effect, used as the section slope of the image lifting line, is within 5% of the lattice's lift ratio at aspect ratio 4 from `h/c` 0.25 up. The lattice's ground effect is converged at 4 chordwise vortices from `h/c` 0.25 up (0.03%).
- `free_surface_chord.rs` (T2034): the same rectangular wings under an `iZsym = −1` plane at `h/c` 0.25 to 2. The 2D plate under a free surface, used as the section slope of the same-sign image lifting line, is within 2.4% of the lattice's lift ratio from aspect ratio 4 to 16 and 3.8% at aspect ratio 1. The aerodynamic centre moves forward, within 0.01 c of the 2D plate's at aspect ratio 8 and 16.
- `image_alpha_squared.rs` (T2038): the rectangular wings of aspect ratio 1 to 16 at `h/c` 0.1 to 1, solved at α = ±0.02. Their lift slope ratio is within 0.5% of the combined image model from aspect ratio 8 up and 1.3% at 4. `CL_αα` is negative on both sides of the plane, and at aspect ratio 16 `CL_αα/CL_α²` is within 8% of the 2D plate's `cl_αα/cl_α²`.
- `ground_second_order.rs` (T2040): the AR 8 wing over the ground follows `CL_α α + CL_αα α²` within 0.2% (`h/c` 0.25) and 0.3% (`h/c` 1) of the lift up to α = 0.1. `CL_αα/CL_α²` is 1.02 and 0.84 times the 2D plate's ([`analytic::ground_flat_plate_2d_second_order`](../../crates/volar-theory/src/analytic.rs)).
- `ground_cla_alpha.rs` (T2042): AVL's reported `CL_α` (from its unit sensitivities, as DERMATS builds it) equals the central difference of its CL in α to 1e-10 near the ground, so its derivatives carry the second-order force.
- `ground_incidence.rs` (T2047): the 2D plate over the ground turned by section incidence and by α (±1°, equal chordwise panels); each matches its 2D model ([`analytic::plates_incidence_2d`](../../crates/volar-theory/src/analytic.rs) and `ground_flat_plate_2d_second_order`) within 0.01% in slope and 0.04% in the α² part.
- `wing_ground_incidence.rs` (T2049): flat wings of AR 4, 8 and 16 over the ground, turned by incidence and by α; `CL_θθ/CL_αα` is below the 2D ratio by 2.5%, 0.8% and 0.3%.
- `surface_incidence.rs` (T2051): the 2D plate under a free surface, turned by incidence and by α; extrapolated in `1/N` from 32 and 64 side pairs, both match their 2D models within 0.04%.
- `camber_ground.rs` (T2053): the 2D plate with NACA 2412 and 4412 camber over the ground at α = 0 and ±1°; against [`analytic::plate_normals_2d`](../../crates/volar-theory/src/analytic.rs) fed with AVL's own normal tilts, `cl(0)` within 3e-5 and the slope within 5e-5 with 16 side pairs.
- `flap_ground.rs` (T2055): the 2D plate with a flap hinged at 0.7 chord over the ground; against [`analytic::plate_flap_2d`](../../crates/volar-theory/src/analytic.rs) (circulation linear in the deflection, as AVL superposes control sensitivities) within 1e-4 with 16 side pairs.
- `flap_drag_ground.rs` (T2067): the 2D flap plate over the ground has no drag (d'Alembert): the lumped model's x forces cancel to below 1e-18, and AVL's near-field drag is below 1e-5 of cl² with 16 side pairs, falling as 1/N³ (×8 from 16 to 32 pairs at `h/c` 1).
- `flap_cdi_ground.rs` (T2069): the AR 8 flapped wing's Trefftz `CDi/CL²` over the ground, lifted by the flap or by α; the ground cuts it to ×0.276 (flap) and ×0.264 (α) at `h/c` 0.25, against ×0.287 from the combined model and ×0.321 from the plain image lifting line.
- `elevator_ground.rs` (T2085): an AR 4 tail with a full-span elevator, 4 chords behind an AR 8 wing at the same height; the ground raises the tail-alone `CL_δe` ×1.406 at wing `h/c` 0.25 and ×1.066 at 1 (combined model ×1.425 and ×1.074), the pair's only ×1.354 and ×1.045.
- `tail_upwash_ground.rs` (T2086): the wing gains 0.0461 of the tail's lift change in free air, ×0.480 of that at `h/c` 1 and ×0.061 at 0.25; one tail horseshoe with its ground image ([`analytic::horseshoe_upwash`](../../crates/volar-theory/src/analytic.rs)) gives ×0.495 and ×0.064.
- `tail_downwash_ground.rs` (T2088): `1 − dε/dα` at the tail is 0.711 in free air, 0.892 at `h/c` 1 and 1.000 at 0.25; the wing's image lifting line cut into horseshoes with their images gives 0.687, 0.864 and 0.965. `tail_chord_downwash.rs`, `tail_spanwise_downwash.rs` and `tail_downwash_avl_load.rs` (T2089 to T2091) rule out the chordwise sampling, the span position and the wing's load as the cause of the gap.
- `tail_downwash_off_plane.rs` (T2092): with the tail raised off the wing's plane the gap closes, from 0.024 in the plane to −0.0004 one wing chord above in free air (0.028 to −0.004 at `h/c` 1).
- `neutral_point_ground.rs` (T2094): the same pair with the tail one wing chord above the wing; AVL's neutral point is 0.854 c in free air, 0.890 c at `h/c` 1 and 0.777 c at 0.25. Built up from each surface alone and AVL's `1 − dε/dα` it is within 0.004 c, with T2092's model of `1 − dε/dα` within 0.006 c.
- `neutral_point_surface.rs` (T2095): under a free surface the neutral point moves forward to 0.755 c with the tail one chord deep and 0.630 c at a quarter chord; the build-up is within 0.0033 c.
- `pitch_damping_ground.rs` (T2098): the pair's `Cm_q` is −39.24 in free air, −40.83 at `h/c` 1 and −42.75 at 0.25. The wing alone plus the tail alone is 3.4%, 1.7% and 0.6% above it (the ground cuts the rate-induced downwash at the tail); Etkin's `Cm_q,w − 2 a_t V_H l_t/c` with the tail-alone slope is 6.3%, 7.8% and 8.7% below.
- `short_period_ground.rs` (T2097): the pair with a mass table, trimmed at 20 m/s; the short period is 21.03 rad/s in free air, 22.85 at `h/c` 1 and 26.10 at 0.25, with a damping ratio near 0.76 throughout. Etkin's two degrees of freedom from AVL's own derivatives are 8.6% high in frequency with the table's mass alone and within 0.03% with AVL's apparent mass and inertia added (AVL's apparent mass has no ground term).
- `pitch_damping_surface.rs` (T2100): under a free surface the pair's `Cm_q` falls to ×0.919 with the tail one chord deep and ×0.723 at a quarter chord. The wing alone plus the tail alone overshoots by 5.1% and 6.0% (the same-sign images raise the rate-induced downwash at the tail); Etkin's estimate is 4.7% and 3.9% below.
- `rate_downwash.rs` (T2102): the wing's rate load costs the tail 3.35% of its rate lift in free air, 1.72% and 0.65% over the ground at `h/c` 1 and 0.25, and 4.99% and 5.84% under the surface at tail depth/c 1 and 0.25, the size of the parts' overshoot of `Cm_q` in T2098 and T2100; the wing's own rate load fed through horseshoes with their images gives 3.04%, 1.58%, 0.64%, 4.47% and 5.17%.
- `fin_ground.rs` (T2104): a fin (aspect ratio 1.5) 4.2 wing chords behind an AR 8 wing, its root in the wing's plane; the ground raises the fin's `CY_β` ×1.0471 at wing `h/c` 0.25 and ×1.0093 at 1, and a discrete lifting line of the fin and its mirror image across the gap gives ×1.0465 and ×1.0105. The wing adds nothing to the sideslip derivatives (the pair equals its parts to 0.02%).
- `fin_on_ground.rs` (T2105): the fin standing on the ground gains ×1.556 (Helmbold at twice the aspect ratio ×1.606, the lifting line ×1.387); a gap of 0.05 and 0.1 fin heights leaves ×1.124 and ×1.084 (image line within 1.2%).
- `fin_effective_ar.rs` (T2107): Helmbold's slope at the image line's effective aspect ratio overestimates the fin's ground gain at every gap, by 2.9% standing on the ground and 3.4%, 2.8%, 1.7% and 1.0% at gaps of 0.05 to 0.5 fin heights; with a gap the plain image line is closer.
- `fin_surface.rs` (T2108): a fin hanging below a free surface loses side force, ×0.861 with its root at the surface and ×0.907, ×0.931 and ×0.964 at gaps of 0.05, 0.1 and 0.25 fin heights; the lifting line with an opposite-circulation image gives ×0.876, ×0.915, ×0.935 and ×0.963.
- `fin_yaw_damping.rs` (T2110): the wing-fin pair's `Cn_r` is −0.1309 in free air and rises ×1.0089 at `h/c` 1 and ×1.0467 at 0.25, as the fin's slope does; the pair equals its parts to 0.02%, and Etkin's estimate with the quarter-chord arm is 9.6% low.
- `fin_rate_arm.rs` (T2111): with the rate arm taken to the fin's three-quarter chord Etkin's `Cn_r` is within 2.6%, 0.7% and 0.2% of AVL's at arms of 2, 4 and 8 fin chords (quarter chord: 22%, 12% and 6% low).
- `tail_rate_arm.rs` (T2113): for a horizontal tail alone, Etkin's `CL_q` and `Cm_q` with the rate arm at the three-quarter chord are within 1.8%, 0.5% and 0.13% of AVL's `Cm_q` at arms of 2, 4 and 8 tail chords (quarter chord: `Cm_q` 21%, 12% and 6% low).
- `tail_damping_ground.rs` (T2115): near the ground the tail's `Cm_q` rises ×1.1089 at `h/c` 1 and ×1.7029 at 0.25, following its `CL_α` gain (×1.1093, ×1.7044) to 0.1%; `CL_q` rises ×1.1078 and ×1.6901.
- `tail_damping_surface.rs` (T2117): under a free surface the tail's `Cm_q` falls ×0.9105 at `h/c` 1 and ×0.7041 at 0.25, following its `CL_α` gain (×0.9101, ×0.7036) to 0.07%; `CL_q` falls ×0.9114 and ×0.7081.
- `image_span_loads.rs` (T2036): the AR 8 wing at `h/c` 0.25, strip by strip. The combined model is 4.8% to 5.1% high over the ground and 2.3% to 2.6% high under the surface all along the inner wing, and agrees at the tip (0.1% and 1.3%).
- `ground_ac.rs` (T2032): the aerodynamic centre of the same wings (aspect ratio 1 to 16) moves aft near the ground. At aspect ratio 8 and 16 from `h/c` 0.25 up it stays within 0.008 c of the 2D plate's centre, and its shift is 1.04 to 1.10 times the 2D shift.
- `wing_ground_lift.rs` (T2028): bd's polyhedral wing, its root 2.5 above the ground under a 10.5 chord, gains 16.6% lift at half a pod diameter of clearance, twice what the image lifting line at the wing's mean height gives.
- `tunnel_walls.rs` (T437): floor and ceiling as explicit image rows against Glauert's tunnel correction.
- `tunnel_2d.rs`, `tunnel_camber.rs`, `tunnel_flap.rs` (T460 to T462): a wing between y-walls tends to thin-airfoil theory (`cl_α` within 1% of 2π with 32 image pairs).
- `tunnel_ground.rs`, `tunnel_closed.rs`, `free_surface_2d.rs`, `free_surface_channel.rs` (T463 to T466): the 2D plate over the ground, in a closed tunnel, under a free surface and between a floor and a free surface, against the lumped-vortex image references (0.04% to 0.3%).

## Differences found

- Cross-component core (T417): an explicit mirror wing in a different `COMPONENT` from the real wing gets the larger cross-component core in `VVOR`, which moves the loads by about 7e-5 at `h/b` 0.2. The image itself always uses the real vortex's small core. Put explicit mirror wings in the same component to reproduce the image exactly.
- Near the ground the lattice feels the ground along the chord: its lift ratio is 1.225 at `h/b` 0.1 against 1.170 from Helmbold's slope at Wieselsberger's effective aspect ratio, and image lifting lines miss 6% to 34% of the near-ground rise in `Cl_p` and `CL_α` (T456). This is lifting-surface physics that lifting-line models leave out, not an AVL error.
- The chordwise images dominate close to the ground (T2030): at aspect ratio 4 and `h/c` 0.25 the 2D plate gains 52% and the trailing-vortex images 23%, against the lattice's 64%. At α = 0.05 the combination overstates the lattice's gain by 9% to 14% at aspect ratio 4 to 8 and by up to 47% at aspect ratio 1. At aspect ratio 4 and up most of that is the lattice's second-order lift (see below); on the lift slope the combination is within 1.5%. At aspect ratio 1 and 2 the combination itself is 2% to 9% off. On bd (T2028) the image lifting line gives half of the lattice's gain at half a pod diameter of clearance, and slightly more than the lattice's at three diameters.
- Near the plane AVL's lift is not linear in α (T2038): the image vortices slow the flow at each bound vortex in proportion to its circulation, so the Kutta-Joukowski force gains a part in α². It is negative both over the ground and under a free surface (−4.8% and −2.0% of the lift at α = 0.05 on the AR 8 wing at `h/c` 0.25), and it is the gap that T2030, T2034 and T2036 saw at α = 0.05: uniform along the inner wing, smaller at the tip. On the lift slope the combined image model is within 0.5% from aspect ratio 8 up.
- The second-order lift grows with α (T2040): on the AR 8 wing at `h/c` 0.25 it is 10% of the lift at α ≈ 0.105 rad (6°), and 2.5% at α = 0.15 at `h/c` 1. It acts within 0.01 c of the quarter chord, so it takes lift with little pitching moment of its own. A trim or stability analysis close to the ground at moderate α should use AVL's solution at that α rather than its slopes at small α.
- AVL's stability derivatives near the ground depend on α (T2042): on the AR 8 wing at `h/c` 0.25 the lift slope falls by 10% at α = 0.05 and 23% at α = 0.12, against 0.3% and 1.5% in free air. A slope taken at small α overstates the slope at α = 0.1 by 24%.
- Incidence and α are not the same near the ground (T2047): AVL turns only the normal for a section incidence, so its tangency condition gains `u sin θ` from the image's streamwise velocity, and the lift in θ² is 1.60 times the lift in α² at `h/c` 0.1, 1.95 at 1 (tending to 2 far away). Wings follow the 2D ratio from AR 8 up (T2049): 1.62 against 1.64 at AR 8, `h/c` 0.1. Under a free surface the ratio is 1.38 at `h/c` 0.1 and 1.94 at 1 (T2051).
- Camber and α interact near the ground (T2053): the slope at α = 0 of a 2412 plate is 17% below the flat plate's at `h/c` 0.1 (4412: 32%), and the ground raises the camber's lift less than the α lift (×1.81 against ×2.57). In free air the two add.
- A flap is not a turned camber line near the ground (T2055): AVL's control circulation is linear in the deflection, so the flap's second-order lift is 0.60 of a really turned flap's at `h/c` 0.1 and 0.51 at 1. Flap and α interact: the flap's lift slope falls by 29% from α = 0 to 3° at `h/c` 0.1.
- A flap's lift costs more induced drag than α's (T2069): on the AR 8 wing `CDi/CL²` with the flap is 6.2% higher at `h/c` 0.25, 3.2% at 1 and 1.7% in free air.
- AVL's flat wake meets a tail in the wing's own plane (T2092): there the lattice tail feels less of the wing's downwash than the wake sheet sampled on a line, by 0.024 in `1 − dε/dα` in free air; one wing chord above the plane the two agree. Near the ground the downwash at a coplanar tail nearly vanishes in AVL (`dε/dα` 0.0002 at `h/c` 0.25, T2088).
- The ground moves the aerodynamic centre aft (T2032), as the 2D plate over the ground does: on a high-aspect-ratio wing the lattice follows the plate, and shifts 1.2 times as far at `h/c` 0.1 at α = 0.05 (1.08 times at α = 0.001). On an aspect-ratio-1 wing the shift is 0.90 of the 2D value at `h/c` 0.1 and 0.35 at `h/c` 1. A low wing near the ground is therefore more stable in pitch than in free air, which lifting-line models do not show.
- Under a free surface the 2D plate inside the same-sign image lifting line follows the lattice within 2.4% on wings of aspect ratio 4 to 16 at α = 0.05 (T2034), closer than over the ground (T2030) only because the surface's second-order lift is smaller there. The surface takes lift (0.69 of free air at `h/c` 0.25) and moves the aerodynamic centre forward, so a hydrofoil just under the surface is less stable in pitch than in deep water.
- AVL's force uses the local velocity, which the ground image slows, so near the ground `CL` has a part even in α (12% of the lift of a 2D plate at `h/c` 0.1 and α = 0.02 rad, T463).
- Under a free surface the y-wall images of a 2D tunnel no longer cancel the trailing vortices' downwash: the span gap doubles (T465).

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. L. M. Milne-Thomson, *Theoretical Hydrodynamics*, 5th ed., Macmillan, 1968.
3. J. N. Newman, *Marine Hydrodynamics*, MIT Press, 1977.
4. B. W. McCormick, *Aerodynamics, Aeronautics and Flight Mechanics*, 2nd ed., Wiley, 1995.
5. M. Drela and H. Youngren, AVL 3.52 documentation, `reference/avl-3.52/avl_doc-AVL350-04242025.txt`.
6. AVL 3.52 source, `reference/avl-3.52/src/aic.f` (VVOR).
