# AVL's near-field force: free stream, induced drag and the bend force

AVL prints two sets of forces: the near-field totals (`CLtot`, `CDtot`, summed from the Kutta-Joukowski force on every bound vortex leg) and the Trefftz-plane values (`CLff`, `CDff`). This page explains exactly how the two relate. The result to take away: the near-field force is the free-stream force, whose lift is the Trefftz CL, plus an induced force; the induced force is a drag along body x plus, on wings that are not flat, a normal force made where the wing bends, and at sideslip AVL's Trefftz CL is high by 1/cos β.

## In short

A lifting vortex feels a force at right angles to the flow it sits in. Part of that flow is the free stream, which gives the lift; part is the flow the wing's own vortices induce, which tilts the force back and gives the induced drag. AVL's wake runs straight back along the body x axis, so on a flat wing the induced force points along that axis at every angle. On a wing with dihedral the two halves are not in one plane, and each half's vortices push air backwards over the other, which adds a little lift at the bend. In sideslip, the free stream crosses a straight wing at an angle and only its part across the span lifts, while AVL's Trefftz plane counts the whole span.

## Theory

The Kutta-Joukowski force on a bound leg `l` of circulation `Γ` in the local velocity `V` (Katz and Plotkin [1], section 12.3), as an AVL coefficient with unit free stream:

```text
CF = 2 Σ Γ (V × l) / Sref,   V = V∞ + (u, v, w)_induced
```

Split by velocity part, with lift and drag in AVL's stability axes (rotated by α only):

```text
free stream:  2 Σ Γ (V∞ × l) / Sref   ⟂ V∞, lift = 2 Σ Γ l_y cos β / Sref
v, w induced: Γ (0, v, w) × l = Γ (v l_z − w l_y, w l_x, −v l_x)
u induced:    Γ (u, 0, 0) × l = Γ (0, −u l_z, u l_y)
```

On a flat wing, swept or not, only the body-x term survives in the induced part, so with `Fx` the induced force

```text
CD = Fx cos α,   CL = cos β · CL_ff − Fx sin α   ⇒   CL + CD tan α = cos β · CL_ff
```

Whenever the induced force has a body-z part `Fz` (dihedral, bends, junctions), the same algebra gives

```text
CL + CD tan α − cos β · CL_ff = Fz / cos α
```

A straight bound vortex induces no velocity along itself and only normal velocity in its own plane, so `u` is zero on any planar lattice; it appears where two parts of the lattice are not coplanar, and it is quadratic in the circulation, like the induced drag: `Fz = k CL²`.

## How AVL does it

- `aero.f` `SFFORC` sums `Γ (V × l)` on every bound leg with `V` the free stream, rotation and the velocity all horseshoes induce at the leg's midpoint (`VELSUM`), including the other bound legs. Forces are formed in body axes and `CL`, `CD` taken in stability axes.
- `atpforc.f` `TPFORC` puts the Trefftz plane normal to body x and takes `CLff = 2 Σ Γ Δy / Sref` over the wake trace, with the full trace width.
- AVL's documentation recommends the Trefftz-plane drag for induced drag.

## In VOLAR

- [`volar_aero::vortex_forces`](../../crates/volar-aero/src/sfforc.rs) (SFFORC's bound-leg forces) and [`volar_aero::tpforc`](../../crates/volar-aero/src/tpforc.rs) (the Trefftz plane) port these routines; [`volar_aero::solve`](../../crates/volar-aero/src/exec.rs) returns both sets.
- The tests below run the public chain (`normalwash_aic`, `unit_solutions`, `gamsum`, `velocity_matrices`, `velsum`) to split each leg's force by velocity part.

## Checks

| Key | Value | Finding | Test |
|---|---|---|---|
| `a_flat` | 4.2139 | Flat AR 6 rectangle: Trefftz CL = A sin α exactly, A per radian | `induced_force_3d.rs` (T491) |
| `trefftz_excess_beta_0.2` | 2.034% | AVL's Trefftz CL above cos β · near-field free-stream lift at β 0.2 | `sideslip_induced.rs` (T494) |
| `extra_lift_dihedral_10` | 1.7156e-3 | CL + CD tan α − CL_ff on the 10° dihedral rectangle at α 0.1 | `dihedral_lift.rs` (T496) |
| `k_nc4_dihedral_10` | 0.0549 | k / Γ = Fz / CL_ff² / dihedral (radians), nc 4 | `u_lift_scaling.rs` (T498) |
| `gull_fz` | -6.686e-4 | Fz of the gull wing (10° to y 0.3, then −5°) | `anhedral_gull.rs` (T2001) |
| `tee_net` | -4.253e-4 | Fz of a plate on a fin at β 0.1 | `tee_junction.rs` (T2002) |

`crates/volar-theory/tests/induced_force_page.rs` (T2003) recomputes each value in this table and checks it to the digits shown. The other claims:

- `induced_force_3d.rs` (T491): near-field remainder `CL − A sin α = −CD_ff sin α` on the rectangle to a constant 3.7e-5 (its near/Trefftz drag gap), cubic in sin α to 1e-13.
- `swept_remainder.rs` (T492) and `camber_remainder.rs` (T493): the remainder equals `−CD tan α` to 1e-11 on the 30° swept wing and on a NACA 2412 wing (circulation `A sin α + B cos α` exactly).
- `sideslip_induced.rs` (T494) and `sideslip_side_force.rs` (T495): `CL + CD tan α = cos β · CL_ff` to 1e-12 on flat and swept wings; on dihedral wings near-field `CY = k cos β CY_ff` with constant `k`.
- `dihedral_lift.rs` (T496) and `u_lift_wings.rs` (T497): the free-stream lift is the Trefftz CL to 1e-15, the v, w force is the Trefftz drag along body x, and `Fz / cos α` is the whole extra lift to 1e-15; swept wings with dihedral add `−v l_x`.
- `v_lifting_line.rs` (T499) and `u_lift_convergence.rs` (T2000): the other half's bound legs give the whole `u` force (Biot-Savart to AVL's 5.7e-9); `k / Γ` falls from 0.093 at nc 1 to a limit of 0.0501.
- `anhedral_gull.rs` (T2001) and `tee_junction.rs` (T2002): anhedral reverses `Fz` exactly; bends add up roughly; a loaded fin induces opposite `u` forces on the plate halves.

## Differences found

- AVL's Trefftz CL at sideslip is high by 1/cos β (0.5% at β 0.1, 2.0% at 0.2, 8.6% at 0.4), because its Trefftz plane is normal to body x rather than to the free stream; a plane normal to the free stream would see the span shortened by cos β. The drag is not affected. VOLAR keeps AVL's value (logged as AVL behaviour).
- AVL's `CD` is a stability-axis force (rotated by α only): the wind-axis drag at sideslip is `CD cos β − CY sin β`.
- On non-planar wings the near-field lift exceeds the free-stream lift by `Fz / cos α`, a force that depends on the chordwise lattice (k / Γ from 0.093 at one chordwise vortex to 0.050 converged), so one-vortex "lifting line" models overstate it by about 85%.

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. M. Drela and H. Youngren, *AVL 3.52 User Primer*, `reference/avl-3.52/avl_doc-AVL350-04242025.txt`.
