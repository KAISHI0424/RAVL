# The CD(CL) profile-drag polar

AVL's vortex lattice gives only induced drag. Profile (skin-friction and pressure) drag comes from an optional `CDCL` line that defines a simple drag polar per section: two parabolas joined at the drag minimum, with a steep quadratic rise beyond two "stall" points. RAVL ports it exactly, and the plot below is drawn from the port.

## In short

A wing section's drag depends on how much lift it makes. AVL describes that with three (CL, CD) points: the drag at a low-lift limit, the minimum drag, and the drag at a high-lift limit. Between them the drag follows two parabolas; beyond them it rises quickly to mimic stall. This is the textbook "parabolic drag polar" used in aircraft performance, made lopsided so the minimum can sit at any lift.

## Theory

The parabolic drag polar (Anderson [1], chapter 6; Raymer [2], chapter 12):

```text
CD = CD_min + K (CL − CL_min)²
```

AVL uses one such parabola on each side of the minimum, each passing through its outer point (`cdcl.f` lines 93 and 100):

```text
CD = CD0 + (CDx − CD0) · ((CL − CL0) / (CLx − CL0))²     x = neg below CL0, pos above
```

Beyond the outer points AVL adds an empirical stall rise of `cdinc = 0.05` in CD over `clinc = 0.2` in CL (line 59), quadratic in the CL overshoot. That part has no textbook basis; it only keeps the drag growing past stall.

![CD(CL) polars of AVL's sample files](cdcl-polars.svg)

The plot shows every `CDCL` polar in AVL's sample files: two in `testcdcl-section.avl` (one per section) and one surface default in `testcdcl_surface.avl` (the same numbers as the first, drawn dashed on top of it). Dots mark the three defining points.

## How AVL does it

- Documentation: the `CDCL` keyword takes `CL1 CD1 CL2 CD2 CL3 CD3` (documentation [3], lines 612 to 613); "the function is parabolic between CL1..CL2 and CL2..CL3, with rapid increases in CD below CL1 and above CL3" (lines 618 to 619). Polars are interpolated between sections, so a surface must give `CDCL` for all sections or none (lines 1005 to 1007).
- `cdcl.f` `CDCL` (line 21) evaluates CD and dCD/dCL. The stall constants are on line 59. The "matching parameters that make the slopes smooth at the stall joins" (line 76) are `cdx1` and `cdx2` (lines 77 and 78); the stall-side slopes use them on lines 88 and 111.

## In RAVL

- [`ravl_aero::cdcl::cdcl`](../../crates/ravl-aero/src/cdcl.rs): the port, bit-identical to AVL on 432 probe rows (T127). Out-of-order points give `Err(PolarOrderError)` where AVL prints its message and returns zero drag.
- [`ravl_io::avl::CdCl`](../../crates/ravl-io/src/avl/model.rs): the parsed `CDCL` line, ordered as AVL orders it.
- [`ravl_theory::plots`](../../crates/ravl-theory/src/plots.rs) and the `theory-plots` binary write the plot above from the port.

## Checks

In [`crates/ravl-theory/tests/plots.rs`](../../crates/ravl-theory/tests/plots.rs):

- The committed plot equals what `theory-plots` writes, so it cannot drift from the code.
- Every drawn point equals `cdcl` at its CL to the SVG's rounding.
- Between the points the polar is exactly the two parabolas above (1e-15), passes through the three points, has zero slope and the least drag at the minimum, and is continuous at the stall joins.

## Differences found

1. The slope is not smooth at the stall joins, although the code's comment (line 76) says it is. CD is continuous there, but on the stall side the slope is the parabola's slope divided by (CLpos − CL0) at the upper join, and by (CL0 − CLneg) at the lower one, so the two sides agree only when that CL difference is 1. Found while porting (T127); T148 will measure the jump for every sample polar. It matters for trim and derivatives, which use dCD/dCL.
2. The stall rise is empirical (`cdinc`, `clinc`), not from theory; AVL's documentation calls it a "rapid increase" without giving the rule.

## References

1. J. D. Anderson, *Introduction to Flight*, 8th ed., McGraw-Hill, 2016 (the drag polar).
2. D. P. Raymer, *Aircraft Design: A Conceptual Approach*, 6th ed., AIAA, 2018 (drag polar and profile drag).
3. AVL 3.52 documentation: [`avl_doc-AVL350-04242025.txt`](../../reference/avl-3.52/avl_doc-AVL350-04242025.txt); source: [`cdcl.f`](../../reference/avl-3.52/src/cdcl.f).
