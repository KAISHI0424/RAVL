# Interference between two-dimensional plates

Two lifting surfaces close together change each other's lift: a biplane's planes, a tandem wing, a canard and its wing, or a hydrofoil pair under the water surface. This page collects VOLAR's checks of two flat plates in two-dimensional flow (between side walls, as on the [tunnel-corrections page](tunnel-corrections.md)) against a lumped-vortex reference with two plates. The result to take away: AVL's lattice gets the split of lift between the plates right to 1e-4 even where each plate's own lift still carries the side walls' span gap, because the gap scales both plates alike.

## In short

Each plate makes an upwash ahead of it and a downwash behind it. A plate that sits ahead of the other gets the other's upwash and lifts more; the one behind sits in the downwash and lifts less. Stacked one above the other with no stagger they share the lift equally, and each lifts less than alone. The ground lifts both and moves load to the rear plate; a water surface above takes lift away, most from the nearer plate. The plot shows the front plate's share against the stagger.

## Theory

Each plate is `n` panels with a vortex at the panel's quarter point and a flow-tangency point at its three-quarter point (Katz and Plotkin [1], sections 5.4 and 11.1); the plates' vortices all enter one linear system. A vortex `Γ` at `(x0, z0)` induces at `(x, z)`

```text
w = −Γ (x − x0) / (2π r²),   r² = (x − x0)² + (z − z0)²
cl = 2 ΣΓ / (V c),   cm_c/4 = −2 ΣΓ (x − c/4) / (V c²)   (per plate)
```

An image plane at `z = h` adds a vortex `±Γ` at `(x0, 2h − z0)`: `+` for a free surface (Newman [3], section 6.18), `−` for the ground (Katz and Plotkin [1], section 5.6). For point vortices far apart in tandem (stagger `s`), each plate sees the other's vortex:

```text
cl_1 ≈ 2π + cl_2/(2s),   cl_2 ≈ 2π − cl_1/(2s)   →   (1 − cl_2/cl_1) s → 1
```

Munk's stagger theorem (Munk [2]) concerns the total induced drag of a 3D system at a fixed lift distribution, not the lift slope. In 2D at fixed incidence both change with stagger: at gap 0.5 c the pair's total `cl_α` is 9.19 unstaggered and 10.10 at 0.5 c stagger, while the front plate's share goes from 0.50 to 0.61.

![The upper plate's share of the pair's cl_α against stagger](plate-interference.svg)

The plot shows two plates of chord 1, the lower one `gap` below and `stagger` behind the upper one, from `analytic::plates_flat_2d` (lines, 50 panels per plate) and from VOLAR at `N` 32 image pairs of the side wall (circles, fresh solves, 4 chordwise vortices). Reversing the stagger swaps the plates, so the curves are point-symmetric about 0.5.

## How AVL does it

- Several surfaces are one vortex lattice: `aic.f` `VVOR` sets up the influence of every horseshoe on every control point regardless of surface, and `asetup.f` solves them together. Two surfaces in the same `COMPONENT` use the small self core for each other (`VVOR` lines 96 to 106); in different components the larger cross-component core applies, which matters for surfaces closer than a strip width.
- Surface forces (`aero.f` `SFFORC`) are summed per surface, so each plate's `CL` is printed on its own.
- The ground and the free surface are AVL's `iZsym = +1` and `−1` planes (documentation [4], lines 296 to 298 and 318).

## In VOLAR

- [`volar_aero::solve`](../../crates/volar-aero/src/exec.rs) returns per-surface coefficients (`Solution::surfaces`).
- [`volar_theory::analytic`](../../crates/volar-theory/src/analytic.rs): `plates_flat_2d` (several plates, optional free surface) and `plates_with_image_2d` (any image plane and sign).
- [`volar_theory::plots`](../../crates/volar-theory/src/plots.rs) (`two_plate_lattice`, `interference_share`, `interference_rows`, `interference_svg`) and the `theory-plots` binary write the plot above.

## Checks

- `crates/volar-theory/tests/plate_interference_plot.rs` (T477): the committed plot is current, every point equals a fresh solve or the reference; the lattice share is within 1e-4 of the reference (largest 4.6e-5 at gap 0.5, stagger ±0.25); reversing the stagger swaps the shares to 1e-9.
- `surface_biplane.rs` (T467): an unstaggered pair under a free surface; the surface cuts the nearer plate most (3.62 against 4.28 at depth 0.5 c, gap 0.5 c); Richardson in `1/N` from 16 and 32 within 0.17%.
- `staggered_biplane.rs` (T474): staggered pairs in free air; Richardson from 16 and 32 within 0.03% for each plate.
- `tandem_plates.rs` (T475): plates in one plane, stagger 1.5 to 5 c; the front plate's `cl_α` is 8.52 and the rear's 4.05 at 1.5 c; `(1 − cl_2/cl_1) s` is 0.79 to 0.91 and tends to 1 (0.976 at 20 c).
- `tandem_ground.rs` (T476): the tandem over the ground; the rear plate's share rises from 0.37 in free air to 0.48 at `h` 0.25 c; Richardson within 0.07%.

## Differences found

- None between AVL and the two-plate reference.
- Each plate's own `cl_α` carries the side walls' span gap (about `0.4/N` to `0.6/N` for two plates, larger than one plate's `0.25/N`), so single-plate values need Richardson in `1/N`; the share does not.
- Close to the point-vortex limit the approach is slow: the finite chord keeps `(1 − cl_2/cl_1) s` below 1 by 9% at 5 c (T475), so a "levels off" criterion at moderate stagger is not met.

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. M. M. Munk, *General Biplane Theory*, NACA Report 151, 1923.
3. J. N. Newman, *Marine Hydrodynamics*, MIT Press, 1977.
4. M. Drela and H. Youngren, AVL 3.52 documentation, `reference/avl-3.52/avl_doc-AVL350-04242025.txt`.
5. AVL 3.52 source, `reference/avl-3.52/src/aic.f` (VVOR) and `aero.f` (SFFORC).
