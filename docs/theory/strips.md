# Sections and strips: how MAKESURF builds a surface

A surface in an `.avl` file is a list of sections (leading edge, chord, incidence), moved by `SCALE`, `TRANSLATE` and `ANGLE`. AVL's `MAKESURF` (`amake.f`) turns that list into spanwise strips, each carrying a chord, an incidence and a row of chordwise vortices. This page explains where the strip edges go, what is interpolated between sections and how, and two places where the code differs from the documentation. The plot below is drawn from VOLAR's port.

## In short

A wing is described at a few spanwise stations, its sections. Between them the wing is assumed to change linearly: the leading edge runs straight and the chord tapers evenly. AVL cuts the wing into narrow strips across the span, places each strip's leading edge, chord and twist by interpolating between the two sections on either side, and makes sure a strip edge always falls exactly on each section, so that a flap starting at a section never straddles a strip.

## Theory

This is the standard lattice layout of vortex-lattice methods (Katz and Plotkin [1], chapter 12; Bertin and Cummings [2], chapter 7): straight-tapered panels between defining stations, a horseshoe vortex per panel, and spanwise strips that should be narrow where the load changes quickly (tips, flap ends, kinks). Between two sections at arc-length fraction f the geometry is linear:

```text
leading edge  r(f) = (1 − f) rL + f rR
chord         c(f) = (1 − f) cL + f cR
```

## How AVL does it

- **Placing the sections** (`amake.f` MAKESURF, lines 273 to 298). Each section's leading edge becomes `SCALE·r + TRANSLATE` per axis and its chord `Xscale·chord` (documentation [3], lines 518 to 541). `ANGLE` is added to every section's `Ainc` (lines 542 to 556); `Ainc` only tilts the flow-tangency condition, it does not rotate the geometry (lines 667 to 670). The interval's width is the y-z distance between the placed leading edges; x does not enter.
- **Where the strip edges go** (lines 101 to 226). AVL measures each section's arc length along the y-z trace of the leading edges (`YZLEN`, lines 101 to 107), then:
    - With no surface `Nspanwise` (or 0), each interval gets its own `Nspan` and `Sspace` from its first section (documentation lines 663 to 665). `SPACER` is called with `2 Nspan + 1` points: odd points are strip edges, even points strip control points (see [Vortex spacing](vortex-spacing.md)). An interval with `Nspan` 0 gets no strips.
    - With a surface `Nspanwise`, the strips are spaced once over the whole span, then each interior section is moved to its nearest edge and the edges on either side are stretched linearly so that the section falls exactly on it. The documentation calls this the spacing being "fudged" (lines 1145 to 1153). If two sections land on the same edge AVL stops with "Cannot adjust spanwise spacing".
- **Each strip** (lines 334 to 385) takes its two edges and its control point as fractions f of its interval's arc length and interpolates the leading edge and the chord linearly. The incidence is interpolated through `chord·sin(Ainc)` and `chord·cos(Ainc)` (lines 295 to 298) and recovered with `atan2`.

![Strips of the b737 sample's wing](strips.svg)

The plot shows the b737 sample's wing (`Nspanwise` 26, `Sspace` −1.1, seven sections). Bold lines are the sections; every one of them carries a strip edge. Dots mark each strip's spanwise control point, drawn at mid-chord.

## In VOLAR

- [`volar_geom::placement`](../../crates/volar-geom/src/placement.rs): `SCALE`, `TRANSLATE` and `ANGLE` (`place_interval`, `surface_intervals`).
- [`volar_geom::span`](../../crates/volar-geom/src/span.rs): the arc lengths and both spacing modes (`span_nodes_by_section`, `span_nodes_uniform`) with AVL's stop.
- [`volar_geom::strips`](../../crates/volar-geom/src/strips.rs): the strips (`surface_strips`, `interval_strips`). Their porting-map rows are under `amake.f` in [`docs/porting-map.md`](../porting-map.md).
- [`volar_theory::plots::strips_svg`](../../crates/volar-theory/src/plots.rs) draws the plot above.

## Checks

In [`crates/volar-theory/tests/strips_plot.rs`](../../crates/volar-theory/tests/strips_plot.rs) (T281):

- The committed plot equals what `theory-plots` writes, and its edges and control points are `surface_strips` bit for bit.
- On b737, plane, bd, supra and vanilla, every interval's first strip starts exactly at its section (bit for bit) and the strip widths add up to the interval's width (1e-12).
- Changing the wing's z `SCALE` leaves every strip fraction unchanged, while folding the same scale into the sections changes them by more than 1e-3.
- The incidence at each strip is the `atan2` of the interpolated `chord·sin` and `chord·cos` (1e-15); on the b737 wing it differs from linear interpolation by up to 0.2506 degrees.

Also [`strip_symmetry.rs`](../../crates/volar-theory/tests/strip_symmetry.rs) and [`planform.rs`](../../crates/volar-theory/tests/planform.rs) (T407, T408) check span, area and mirror symmetry of the strips.

## Differences found

1. **Incidence is not interpolated linearly.** The documentation says "the local chord and incidence angle are linearly interpolated between defining sections" (lines 672 to 673). The code interpolates `chord·sin(Ainc)` and `chord·cos(Ainc)` and takes `atan2`, which weights the incidence by chord. The two agree at the sections and when chord and incidence are constant. On the b737 wing (chord 21 to 18.3, incidence 5 to 0 degrees at the root) the gap reaches 0.25 degrees. VOLAR keeps AVL's way.
2. **Strip spacing ignores `SCALE`.** The documentation says `SCALE` applies "to all x,y,z coordinates" (line 524). The arc lengths that place the strip edges use the sections as written, before `SCALE` (lines 101 to 107), while the strips themselves are then placed on the scaled wing. With unequal y and z scales, as on the b737 wing (z scale 0.07), the strips are spaced for a different dihedral than the one flown. Forces are not wrong, only the strip layout differs from what a pre-scaled file would give. VOLAR keeps AVL's way.

## References

1. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
2. J. J. Bertin and R. M. Cummings, *Aerodynamics for Engineers*, 6th ed., Pearson, 2013.
3. AVL 3.52 documentation: [`avl_doc-AVL350-04242025.txt`](../../reference/avl-3.52/avl_doc-AVL350-04242025.txt), lines 518 to 556 (SCALE, TRANSLATE, ANGLE), 649 to 673 (SECTION) and 1145 to 1153 (spacing fudge).
4. AVL 3.52 source: [`amake.f`](../../reference/avl-3.52/src/amake.f) (MAKESURF).
