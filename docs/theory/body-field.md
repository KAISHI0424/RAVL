# The flow a body induces at the wing: slender-body theory

AVL models each fuselage or pod as a line of sources and doublets on its axis. The surfaces feel that flow through the boundary condition at their control points, so it changes the circulation. This page checks the velocity the body induces at the wing and tail against slender-body theory. The result to take away: away from the body, AVL's body field matches slender-body theory to within 0.5%. Close to the body it matches to within 2 to 5%, depending on how many body nodes the file gives. The familiar 2D cylinder formula `R²/y²` holds only near the body. On bd and supra the bodies reduce the wing lift slightly, mostly through the downwash of their displacement flow. Lifting-line theory driven by that flow predicts the loss to within 10%, but only when the flow along the chord is weighted as thin-airfoil theory says. The bodies' own lift and moment follow slender-body theory to within 0.5%, once the open base at the end of each pod is counted. Their pitch and yaw damping does not: AVL's body force is only half of slender-body theory's, so its body damping is up to twice the slender value. At Mach, AVL's body forces grow as `1/β`, as a wing's lift does, while slender-body theory's do not change. Near the ground they do not change at all, while theory draws a body toward the ground. The body's image does reach the wing, as slender-body theory says it should, and close to the ground it takes more lift from the wing than the body does in free air.

## In short

A body at an angle of attack pushes the crossflow around itself, much like a cylinder in a side wind. Next to the body this gives the wing an upwash, so a wing root near the fuselage sees a larger angle of attack. The body also displaces the oncoming flow, speeding it up beside the widest part and slowing it near the tail. Slender-body theory describes both effects with simple line distributions along the body axis. AVL uses the same kind of line, cut into straight segments of constant strength, so the two agree once the point is a few body radii away.

## Theory

For a slender body of radius `R(x)` in a free stream `U` at angle of attack `α` (Munk [1]; Ashley and Landahl [2], chapter 6), the flow splits into two parts.

- **Crossflow** (`U sin α` across the axis): each section behaves like a 2D cylinder, which is a 2D doublet. Along the axis this is a line of 3D doublets of density `−2π R² U sin α` along z.
- **Displacement** (`U cos α` along the axis): a line of sources of density `U cos α dS/dx` with `S = π R²`.

The velocity at a point is the integral of the 3D doublet and source fields along the axis (Katz and Plotkin [3], section 3.5):

```text
w = ∫ −2π R² U sin α (3 Δz²/r² − 1) / (4π r³) dx
u = ∫ U cos α (dS/dx) Δx / (4π r³) dx
```

It has two limits.

- **Close to the body**, the 2D cylinder: `w = U sin α R² (y² − Δz²) / (y² + Δz²)²`. It changes sign on the lines Δz = ±y.
- **Far from the body**, a point doublet of moment `2 U sin α Vol` and a source-sink pair of moment `U cos α Vol`. Both decay as `r⁻³`. Beside the body they give `w = 2 U sin α Vol / (4π r³)` and `u = U cos α Vol / (4π r³)`.

A wing feels the body's flow as a change of angle of attack that varies along the chord and across the span. Thin-airfoil theory (Abbott and von Doenhoff [5], section 4.3) gives a section's effective angle as a weighted chord average. With `x = c (1 − cos θ)/2`:

```text
Δα_eff = (1/π) ∫₀^π Δα(θ) (1 − cos θ) dθ
```

The trailing part of the chord counts more. Prandtl's lifting line then turns `Δα_eff(y)` into a lift change, including the wing's own induced relief.

A body's own force follows from the same lines (Munk [1]; Ashley and Landahl [2], chapter 6). A closed body carries no lift, only Munk's unstable couple. A body that ends in an open base of area `S_b` at `x_b` also carries a normal force at the base. Per radian, about the reference point `x_ref`:

```text
CL_α = 2 S_b / Sref,     Cm_α = 2 [Vol − S_b (x_b − x_ref)] / (Sref Cref)
CY_β = −2 S_b / Sref,    Cn_β = −2 [Vol − S_b (x_b − x_ref)] / (Sref Bref)
```

In pitch rate the crossflow varies along the body, `w = q (x − x_r)`. Slender-body theory's normal force per length is `ρ U d(S w)/dx`. AVL's body force is the Lagally force on its source line, `ρ U S' w`, which is only the first of the two terms (T443). With `q̂ = q c / 2U`, the two give:

```text
slender body:  CL_q = 4 S_b (x_b − x_r) / (Sref c),           Cm_q = −4 [S_b (x_b − x_r)² − Vol (x_c − x_r)] / (Sref c²)
AVL (Lagally): CL_q = 4 [S_b (x_b − x_r) − Vol] / (Sref c),   Cm_q = −4 [S_b (x_b − x_r)² − 2 Vol (x_c − x_r)] / (Sref c²)
```

At Mach `M`, the crossflow close to a slender body is still 2D incompressible flow (Ward [6], chapter 9). So the normal force and Munk's moment do not depend on Mach at first order. A wing's lift slope, by contrast, grows by about `1/β` with `β = √(1 − M²)`.

Near a ground plane, the wall's image of the body's source line induces a vertical velocity `w` at the body's own sources. By Lagally's theorem (Milne-Thomson [7], section 9.22) a source of strength `m` in a stream `w` feels `−ρ m w`. With `m = U ΔS` per segment, the body is drawn toward the ground: `CFz = −2 Σ ΔS (w/U) / Sref`.

At the wing, the wall adds the field of an image body on the mirrored axis. A plane wall reflects a source line as a source line of the same sign, and a doublet line along the wall's normal as one of the opposite sign (Milne-Thomson [7], method of images). So the image's crossflow field is minus the body's doublet line on the mirrored axis, and its displacement field is the body's source line there.

## How AVL does it

- `aic.f` `SRDSET` sets one source and one doublet strength per body segment (between two body nodes) for each of the six unit flows (three free-stream components and three rotations). It uses the segment's radius and its change in area. A body on a y symmetry plane gets half the area, because its image adds the other half.
- `aic.f` `SRDSET` and `aero.f` `BDFORC` apply Prandtl-Glauert to the bodies as to the surfaces. They stretch the body's x by `1/β` (`DRL(1)/BETM`, `UREL(1)/BETM`) and keep its radius.
- `aero.f` `BDFORC` takes the force on each body segment from the free stream and the rotation alone (`VEFF = VINF + VROT`). A body's own force does not see image planes, the surfaces or other bodies.
- `aic.f` `SRDVELC` gives the velocity of each segment's source and doublet line, and `asetup.f` adds the bodies' velocity at the control points (`WCSRD`) to the right-hand side of every solve.
- At the bound legs (`WVSRD`) the body velocity enters the surface forces only when `LNFLD_WV` is set (`avl.f`). That flag is off by default, so with the default the body changes the surface loads only through the circulation (see T2008).

## In VOLAR

- [`volar_aero::body_velocities`](../../crates/volar-aero/src/body_setup.rs) ports `SRDSET` and `SRDVELC` for every body and every vortex element. [`volar_aero::velsum`](../../crates/volar-aero/src/velsum.rs) adds the result into the total velocity.
- [`volar_theory::analytic::slender_body_velocity`](../../crates/volar-theory/src/analytic.rs) integrates the slender-body lines along an axis whose radius and height are taken as linear between AVL's body nodes. It uses 20 000 midpoint steps.
- [`volar_theory::body_field`](../../crates/volar-theory/src/body_field.rs): `gaps` splits VOLAR's body velocity at each bound leg (total minus the horseshoes' own) into its crossflow and axial parts and compares each with theory. `lift_change` solves a sample with and without its bodies and compares the wing lift change with lifting-line and strip theory ([`analytic::lifting_line_lift`](../../crates/volar-theory/src/analytic.rs)). `bound_leg_split` gives the force that `LNFLD_WV` would add. `body_derivatives` takes the bodies' own derivatives from BDFORC (`Solution.bodies`) by central differences. `body_mach_derivatives` repeats the derivatives at Mach 0.3, 0.5 and 0.7. `body_ground` solves a single body near a ground plane and sums the Lagally image force with [`analytic::source_line_velocity`](../../crates/volar-theory/src/analytic.rs). `image_body_lift` solves a sample with and without its body, in free air and near the ground, and drives the lifting line with the image's angle change. `body_image_wing` takes the image part of the body velocity at the wing's control points (with the ground minus free air) and compares it with [`analytic::doublet_line_velocity`](../../crates/volar-theory/src/analytic.rs) and the source line on the mirrored axis. `body_rates` takes their rate derivatives from BDFORC's unit-rate sensitivities and sums AVL's Lagally closed form over its body segments.

## Checks

| Key | Value | Finding | Test |
|---|---|---|---|
| `bd_wing_near` | 5.04% | bd wing, largest gap beyond 4 body radii (12 body nodes) | `body_upwash.rs` (T2009) |
| `bd_wing_far` | 0.49% | bd wing, largest gap beyond 15 body radii | `body_upwash.rs` (T2009) |
| `supra_inner_near` | 1.74% | supra inner wing, beyond 4 radii (28 body nodes) | `supra_body_field.rs` (T2010) |
| `supra_inner_far` | 0.25% | supra inner wing, beyond 15 radii | `supra_body_field.rs` (T2010) |
| `supra_outer_far` | 0.24% | supra outer wing, which lies wholly beyond 15 radii | `supra_body_field.rs` (T2010) |
| `supra_stab_near` | 1.00% | supra stabilizer, which lies wholly inside 15 radii | `supra_body_field.rs` (T2010) |
| `bd_volume_gap` | 0.53% | π ∫ R² dx over the nodes, above AVL's bd body volume | `body_upwash.rs` (T2009) |
| `bd_body_lift_change` | -0.39% | The bd body's change of the wings' free-stream CL | `bound_leg_body_velocity.rs` (T2013) |
| `bd_lifting_line_gap` | 9.42% | Lifting line with thin-airfoil chord weights, above AVL's wing lift change on bd | `body_lift.rs` (T2012) |
| `supra_lifting_line_gap` | -1.97% | The same on supra | `body_lift.rs` (T2012) |
| `bd_strip_gap` | 22.20% | Strip theory (`2π Δα_eff`, no induced relief), above AVL's change on bd | `body_lift.rs` (T2012) |
| `supra_strip_gap` | 9.64% | The same on supra | `body_lift.rs` (T2012) |
| `bd_wv_cd_counts` | 1.53 | CD (in 1e-4) that `LNFLD_WV` would add on bd's wings | `bound_leg_body_velocity.rs` (T2013) |
| `supra_wv_cd_counts` | 3.02 | The same on supra | `bound_leg_body_velocity.rs` (T2013) |
| `bd_cm_alpha_gap` | 0.48% | bd body's Cm_α above slender-body theory with the base term | `body_pitch.rs` (T2016) |
| `supra_cm_alpha_gap` | 0.18% | The same on supra | `body_pitch.rs` (T2016) |
| `sub_cm_alpha_gap` | 0.12% | The same on the closed sub body (Munk's couple alone) | `body_pitch.rs` (T2016) |
| `bd_cl_alpha_gap` | -0.14% | bd body's CL_α against `2 S_b / Sref` | `body_pitch.rs` (T2016) |
| `bd_munk_alone_gap` | 5.91% | Munk's couple alone, above bd's Cm_α (too unstable without the base term) | `body_pitch.rs` (T2016) |
| `supra_munk_alone_gap` | 14.00% | The same on supra | `body_pitch.rs` (T2016) |
| `bd_cmq_over_slender` | 1.900 | bd body's Cm_q over slender-body theory | `body_rates.rs` (T2018) |
| `supra_cmq_over_slender` | 1.353 | The same on supra | `body_rates.rs` (T2018) |
| `sub_cmq_over_slender` | 2.009 | The same on the closed sub body | `body_rates.rs` (T2018) |
| `bd_clq_over_slender` | -15.65 | bd body's CL_q over slender-body theory (the other sign) | `body_rates.rs` (T2018) |
| `bd_cm_alpha_growth_m05` | 15.47% | Growth of bd body's Cm_α from Mach 0 to 0.5 (`1/β − 1` = 15.47%) | `body_mach.rs` (T2020) |
| `bd_cm_alpha_growth_m07` | 40.03% | The same to Mach 0.7 (`1/β − 1` = 40.03%) | `body_mach.rs` (T2020) |
| `supra_cn_beta_growth_m07` | 40.03% | Growth of supra body's Cn_β from Mach 0 to 0.7 | `body_mach.rs` (T2020) |
| `sub_ground_avl_change` | 0.000000000000 | Largest change of sub body's force and moment coefficients with a ground plane at 1 to 5 diameters | `body_ground.rs` (T2022) |
| `sub_ground_cfz_1d` | -0.03565 | Lagally image theory's CFz on sub's body with the ground one diameter below the axis | `body_ground.rs` (T2022) |
| `sub_ground_cfz_2d` | -0.00935 | The same at two diameters | `body_ground.rs` (T2022) |
| `sub_ground_cfz_5d` | -0.00084 | The same at five diameters | `body_ground.rs` (T2022) |
| `bd_image_cross_far` | 0.67% | Largest gap of the image body's crossflow normalwash at bd's wing to the image slender body, beyond 15 body radii from the image axis, ground 0.5 to 3 diameters below the pod | `body_image_wing.rs` (T2024) |
| `bd_image_disp_far` | 0.17% | The same for the displacement normalwash | `body_image_wing.rs` (T2024) |
| `bd_image_cross_near` | 8.3% | The crossflow gap beyond 4 body radii | `body_image_wing.rs` (T2024) |
| `bd_image_root_over_own_05d` | 0.908 | Image over the pod's own crossflow normalwash on bd's root strip (largest of each), ground half a diameter below the pod | `body_image_wing.rs` (T2024) |
| `bd_image_root_over_own_1d` | 0.542 | The same at one diameter | `body_image_wing.rs` (T2024) |
| `bd_image_root_over_own_2d` | 0.1945 | The same at two diameters | `body_image_wing.rs` (T2024) |
| `bd_image_root_over_own_3d` | 0.087 | The same at three diameters | `body_image_wing.rs` (T2024) |
| `bd_image_lift_05d` | -0.00433 | Change of bd's wing CL from the pod's ground image (the pod's change with the ground half a diameter below it, minus its change in free air), α = 5° | `image_body_lift.rs` (T2026) |
| `bd_image_lift_3d` | -0.00074 | The same at three diameters | `image_body_lift.rs` (T2026) |
| `bd_image_ll_over_avl_05d` | 0.979 | Lifting line driven by the image's angle change over that change, half a diameter | `image_body_lift.rs` (T2026) |
| `bd_image_ll_over_avl_3d` | 0.833 | The same at three diameters | `image_body_lift.rs` (T2026) |
| `bd_wing_ground_factor_05d` | 1.166 | bd's bare wing CL with the ground half a diameter below the pod over its free-air CL | `image_body_lift.rs` (T2026) |
| `bd_image_ll_over_scaled_05d` | 1.320 | Lifting line over the image's change when the whole body effect is first divided by that factor, half a diameter | `image_body_lift.rs` (T2026) |
| `bd_wing_ground_factor_ll_05d` | 1.082 | The same ratio from the lifting line with the wing's ground image at the wing strips' mean height (h/b = 0.063) | `wing_ground_lift.rs` (T2028) |
| `bd_wing_ground_gain_ratio_05d` | 2.02 | AVL's ground gain (ratio minus 1) over that lifting line's, half a diameter | `wing_ground_lift.rs` (T2028) |
| `bd_wing_ground_gain_ratio_3d` | 0.876 | The same at three diameters (h/b = 0.110) | `wing_ground_lift.rs` (T2028) |
| `bd_image_ll_ground_over_avl_05d` | 1.164 | The pod image's lift change from lifting lines (with the wing's image, driven by the whole body flow with the ground, minus free air) over AVL's, half a diameter | `wing_ground_lift.rs` (T2028) |

A bound leg's gap is the larger of two measures: how far the crossflow upwash ratio (theory over AVL) is from 1, and the axial difference divided by the largest axial speed on its strip. The axial velocity changes sign near the trailing edge inboard. `crates/volar-theory/tests/body_field_page.rs` (T2011, T2014, T2017, T2019, T2021, T2023, T2025, T2027, T2029) recomputes each value in this table and checks it to the digits shown. The other claims:

- `body_upwash.rs` (T2009): the crossflow and axial parts add up to the whole body velocity to 1e-15. On bd the 2D cylinder formula is 29% high at y = 4.6 and 6.6 times too high at the tip. The point doublet is 8 to 15% high beyond y = 30. The local decay exponent of the leading-edge upwash is 2.06 inboard and 3.16 outboard.
- `body_lift.rs` (T2012): the bodies take lift from both wings and give some to the tails, whose downwash from the wing weakens. The displacement flow causes the loss: the pod narrows under both wings, so its sources draw the flow in and down. The crossflow part offsets −0.44 (bd) and −0.72 (supra) times the total in strip theory. With a plain chord average instead of the thin-airfoil weights, lifting line is 33% low on bd and 28% high on supra.
- `bound_leg_body_velocity.rs` (T2013): `LNFLD_WV` would also add CL +9.1e-4 (bd) and +4.1e-5 (supra). The naive estimate that a speed-up `u` raises a section's lift by `2u` fails (0.45 and −0.17 times the computed change). The body's u changes sign along the root chord, and its effect through the circulation is small and of the other sign.
- `body_cnb.rs` (T2015) and `body_pitch.rs` (T2016): the same holds in sideslip. Pitch and yaw agree (`Cm_α Cref = −Cn_β Bref`) to 1e-6 on bd and sub and to 7e-5 on supra, whose body axis bends 0.06 in z. `CY_β` is within 0.1% of `−2 S_b / Sref`. The pods' axes sit 1.4 to 1.75 below the reference point, which slender-body theory says does not matter at first order, and AVL agrees.
- `body_rates.rs` (T2018): VOLAR's body rate derivatives equal the Lagally closed form summed over AVL's segments to 1e-6 in yaw on bd, supra and sub. In pitch they agree to 7e-5 on bd and 2e-4 on supra, whose body axes bend in z, which the closed form leaves out.
- `body_mach.rs` (T2020): AVL's body Cm_α, CL_α and Cn_β follow `1/β` to 1e-6 in yaw on bd, supra and sub, and in pitch on bd and sub. Supra's pitch is 3e-5 off, because its bent body axis changes slope under the x stretch.
- `body_ground.rs` (T2022): the image attraction on sub's closed body decays as h^−1.9 from one to two diameters and h^−2.9 from three to five.
- `image_body_lift.rs` (T2026): the image's lift change falls with height (−0.0030 at one diameter, −0.0014 at two), and lifting line gives 0.94 and 0.90 of it there. The image's part as defined also holds the wing's own ground effect acting on the pod's free-air loss, which weighs more as the image weakens; that is why the ratio falls with height.
- `wing_ground_lift.rs` (T2028): AVL's ground gain on bd's bare wing falls from twice the image lifting line's at half a diameter to 1.55 times at one, 1.08 at two and 0.88 at three. Through the image lifting line the pod image's lift change is 1.15 to 1.29 times AVL's, more than the free-air lifting line's 9% (T2012).
- `body_image_wing.rs` (T2024): an image point's gap is the normalwash difference over the size of the theoretical image velocity there, because the normalwash alone crosses zero where the wing passes the image's dipole cone. The gap near the image axis comes from AVL's segment-wise constant strengths, as in free air.
- The lib test `slender_body_velocity_limits`: the integral gives the 2D cylinder field in the middle of a long cylinder to 1e-4, and the point doublet and source-pair fields far from an ellipsoid-like body to 1e-4.

## Differences found

- AVL's body field is slender-body theory with segment-wise constant strengths. The gap near the body shrinks as the file gives more body nodes: 5% with bd's 12 nodes against 1.7% with supra's 28.
- The 2D cylinder formula is not a good estimate of the body's upwash beyond a few radii, because a pod's length is finite: by mid-span the field decays as `r⁻³`, not `r⁻²`. A wing-body interference estimate built on `R²/y²` overstates the effect on the outer wing.
- AVL's body forces are slender-body theory including the open base: Munk's couple alone would make bd's pod 6% and supra's 14% too unstable in pitch and yaw. A body that is not closed carries a normal force at its base. That force is real in AVL, though a real base sheds a wake that potential flow does not model.
- AVL's body pitch and yaw damping is not slender-body theory. Its Lagally force drops the `S w'` half of `d(S w)/dx`, so `Cm_q` and `Cn_r` are 1.9 (bd), 1.35 (supra) and 2.0 (sub) times the slender values. `CL_q` and `CY_r` are dominated by `−4 Vol` instead of the base force, and so have the other sign. VOLAR keeps AVL's force (logged as AVL behaviour, as in T443).
- AVL applies Prandtl-Glauert to its bodies. Their derivatives grow as `1/β` (40% at Mach 0.7), where slender-body theory says they stay the same. For a wing the growth is right (Göthert, T149); for a slender body it overstates the body's moment at Mach. VOLAR keeps AVL's model (logged as AVL behaviour).
- AVL has no ground effect on a body's own force: BDFORC uses only the free stream and rotation, so image planes leave the force unchanged (to 1e-14). Theory draws sub's body toward the ground with CFz −0.036 at one diameter, larger than its free-air lift (none) and of the order of its Munk moment (Cm 0.055 at α 0.05). The image body does change the flow at the surfaces, and correctly: at bd's wing it is the image slender body within 0.7% beyond 15 body radii. On the root strip it is 0.91 of the pod's own crossflow normalwash with the ground half a diameter below the pod, and 0.09 at three diameters. VOLAR keeps AVL's model (logged as AVL behaviour).
- Near the ground the pod's image takes as much wing lift as the pod itself: on bd, half a diameter of clearance more than doubles the body's lift loss. Lifting line driven by the image's flow gives 0.98 to 0.83 of that extra loss (half to three diameters). Dividing the whole body effect by the wing's own ground-effect factor first (1.17 at half a diameter) makes lifting line overshoot by 32%. A local twist near the root gains less from ground effect than the whole wing, so the truth lies between the two splits. A lifting line with the wing's own image (T2028) does not settle it either: it gives only half of AVL's ground gain on bd's bare wing at half a diameter. bd's root chord is 10.5, and its root sits 2.5 above the ground there, so most of AVL's gain is the chord-dominated effect under the inner wing, which a lifting line leaves out. The tips' polyhedral (up to z = 10.4) also keeps the outer wing far from the ground.
- A body's effect on a wing is mainly the angle change of its flow, weighted along the chord, and not a change of dynamic pressure.
- By default, AVL's surface forces leave out the velocity that bodies induce at the bound legs (`LNFLD_WV` off). On bd, including it would raise the induced normal force by 15% (T2008) and CD by 1.5 counts; on supra CD would rise by 3.0 counts (T2013). VOLAR keeps AVL's default (logged as AVL behaviour).

## References

1. M. M. Munk, "The aerodynamic forces on airship hulls", NACA Report 184, 1924.
2. H. Ashley and M. Landahl, *Aerodynamics of Wings and Bodies*, Addison-Wesley, 1965 (Dover 1985), chapter 6.
3. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
4. M. Drela and H. Youngren, *AVL 3.52 User Primer*, `reference/avl-3.52/avl_doc-AVL350-04242025.txt`.
5. I. H. Abbott and A. E. von Doenhoff, *Theory of Wing Sections*, Dover, 1959, section 4.3.
6. G. N. Ward, *Linearized Theory of Steady High-Speed Flow*, Cambridge University Press, 1955, chapter 9.
7. L. M. Milne-Thomson, *Theoretical Hydrodynamics*, 5th ed., Macmillan, 1968, section 9.22 (Lagally's theorem).
