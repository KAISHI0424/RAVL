# Vortex spacing: SPACER and CSPACER

AVL places its horseshoe vortices with two small routines in `sgutil.f`: `SPACER` for the spanwise strips (and body nodes), and `CSPACER` for the chordwise panels of each strip. This page gives the formulas behind the equal, cosine and sine laws, shows where AVL puts the bound vortices and control points, and records AVL's truncated pi. The key result: AVL's chordwise cosine spacing is a "quasi-vortex-lattice" grid on which a flat plate gets thin-airfoil lift exactly for any number of panels.

## In short

A vortex lattice splits each wing into strips across the span and panels along the chord. Where those cuts go matters more than how many there are: the flow changes fastest near the leading and trailing edges and near the tips, so the cuts are packed there. AVL offers three packing laws (equal, cosine and sine) and blends of them, chosen by the `Sspace` and `Cspace` numbers in the input file.

## Theory

Cosine spacing is Glauert's change of variable from thin-airfoil theory (Anderson [1], chapter 4; Katz and Plotkin [2], chapter 5): a point at angle θ along a half circle sits at

```text
x = (1 − cos θ) / 2,     0 ≤ θ ≤ π
```

so equal steps in θ pack points at both ends. Sine spacing uses a quarter circle and packs only one end:

```text
sine:        x = 1 − cos(θ/2)     (packed at x = 0)
minus sine:  x = sin(θ/2)         (packed at x = 1)
```

On a half span from root to tip, minus sine gives the same points as cosine spacing across the whole span, which is why AVL's documentation recommends it for wings without a kink at the centre line [3].

For one chordwise panel the lumped-vortex rule (Katz and Plotkin [2], chapter 11) puts the bound vortex at the panel's quarter chord and the control point at its three-quarter chord; with equal panels that gives the exact flat-plate lift 2πα. James [4] explained why cosine spacing does better still when vortices and control points sit on one grid of equal angle steps, and Lan [5] built the quasi-vortex-lattice method on that idea, with vortices and control points interleaved in θ. AVL's `CSPACER` uses such a grid, and the checks below show it gives a flat plate the thin-airfoil lift exactly.

## How AVL does it

- Documentation [3], lines 1073 to 1115: the parameter runs from −3 to 3; 0 and ±3 are equal, ±1 cosine, 2 sine, −2 minus sine, and "an intermediate parameter value will result in a blended distribution" (line 1105).
- `SPACER` (`sgutil.f` line 235) computes `N` points with `THETA = FRAC·PI` and blends the three laws with weights `PEQU`, `PCOS`, `PSIN` (lines 261 to 291):

    ```text
    PSPACE ≥ 0:  X = PEQU·FRAC + PCOS·(1 − cos θ)/2 + PSIN·(1 − cos(θ/2))
    PSPACE ≤ 0:  X = PEQU·FRAC + PCOS·(1 − cos θ)/2 + PSIN·sin(θ/2)
    ```

    Its pi is the constant `3.1415926535` (line 259), not the full value.
- MAKESURF (`amake.f` lines 130 to 170) calls `SPACER` with `2N + 1` points for `N` strips: the odd points are the strip edges (`YPT`) and the even ones the strip control points (`YCP`). With cosine spacing each control point is therefore at the middle angle of its strip. Bodies use `SPACER` for their nodes (line 655).
- `CSPACER` (`sgutil.f` line 298) uses the full pi (`4·ATAN(1)`, line 301). For `NVC` panels it divides the chord into `4·NVC` steps and places, in panel `k` (from 1):

    ```text
    equal:   edge 4(k−1)·d,  vortex edge + d,  source edge + 2d,  control edge + d + 2d·CLAF,   d = 1/(4 NVC)
    cosine:  angle steps dθ = π/(4 NVC + 2); edge at (4k−3) dθ, vortex one step later,
             control point 2·CLAF steps after the vortex;  x = (1 − cos angle)/2
    sine:    the same steps on a quarter circle, dθ = (π/2)/(4 NVC + 1);  x = 1 − cos angle
    −sine:   as sine, but the edge at (4k−4) dθ;  x = sin angle
    ```

    Afterwards the first edge is set to 0 and edge `NVC + 1` (the trailing edge) to 1 (lines 363 and 364), so on the cosine and sine laws the leading panel starts at the leading edge rather than one angle step behind it.

    `CLAF` (documentation lines 951 to 972) moves the control point to scale the section lift slope to 2π·CLAF. MAKESURF calls `CSPACER` once per strip (`amake.f` line 491).

![AVL's spanwise and chordwise spacing laws](vortex-spacing.svg)

The plot shows six strips for each spanwise law (ticks are strip edges, rings the control points from the even `SPACER` nodes) and eight chordwise panels for equal and cosine `CSPACER` spacing with `CLAF` = 1 (dots are bound vortices, rings control points). On the cosine chord row the dots and rings alternate on one angle grid.

## In VOLAR

- [`volar_geom::spacing::spacer`](../../crates/volar-geom/src/spacing.rs) and [`volar_geom::spacing::cspacer`](../../crates/volar-geom/src/spacing.rs): the ports (porting-map rows for `SPACER` and `CSPACER` in [`docs/porting-map.md`](../porting-map.md)), matching the Fortran probes to 1e-15. `spacer` keeps AVL's truncated pi as `SPACER_PI`.
- [`volar_theory::plots::spacing_rows`](../../crates/volar-theory/src/plots.rs) and the `theory-plots` binary draw the plot above from the ports.

## Checks

In [`crates/volar-theory/tests/spacing.rs`](../../crates/volar-theory/tests/spacing.rs) (T404):

- Integer parameters give the documented laws, and intermediate ones blend linearly.
- Sine packs at the start and minus sine at the end; minus sine on a half span equals cosine on the whole span to 1e-10 (not to round-off, because of the truncated pi).
- Equal `CSPACER` panels put vortices at the quarter chord and control points at the three-quarter chord; cosine points are equal steps in angle.
- A flat plate on AVL's chordwise spacing gets thin-airfoil lift 2πα to 1e-12 for every panel count from 1 to 34 and every spacing; the moment is exact for blends of equal and cosine spacing and converges as 1/n² with a sine part.

In [`crates/volar-theory/tests/spacing_plot.rs`](../../crates/volar-theory/tests/spacing_plot.rs) (T280):

- The committed plot equals what `theory-plots` writes, and every mark carries the exact ported value (bit for bit) at its place on the axis.
- All laws start at exactly 0; equal, cosine and minus sine end at exactly 1; plain sine ends 1 − cos(3.1415926535/2) = 1 − 4.49e-11 short of 1.
- Cosine `CSPACER` edges, vortices and control points lie on the angle grid π/(4n+2) to 1e-15.

## Differences found

1. `SPACER`'s pi is `3.1415926535`, 8.98e-11 short of π, while `CSPACER` uses the full value. Cosine and minus-sine end points still round to exactly 1, but sine spacing ends at 1 − 4.49e-11, so with a positive sine part MAKESURF's last strip edge falls 4.49e-11 of the interval short of the section it should reach, and cosine points are 4.5e-11 off symmetric. VOLAR copies this (T220); it is far below any physical effect. Recorded in the [findings note](https://claude.ai/artifact/3kabA6xZBNEPXqg9E9UZcL) with a proposed exact-constants option (T410).

## References

1. J. D. Anderson, *Fundamentals of Aerodynamics*, 6th ed., McGraw-Hill, 2017.
2. J. Katz and A. Plotkin, *Low-Speed Aerodynamics*, 2nd ed., Cambridge University Press, 2001.
3. AVL 3.52 documentation: [`avl_doc-AVL350-04242025.txt`](../../reference/avl-3.52/avl_doc-AVL350-04242025.txt), lines 951 to 972 (CLAF) and 1073 to 1115 (spacing).
4. R. M. James, "On the remarkable accuracy of the vortex lattice method", *Computer Methods in Applied Mechanics and Engineering*, 1972.
5. C. E. Lan, "A quasi-vortex-lattice method in thin wing theory", *Journal of Aircraft*, 1974.
6. AVL 3.52 source: [`sgutil.f`](../../reference/avl-3.52/src/sgutil.f) (SPACER, CSPACER) and [`amake.f`](../../reference/avl-3.52/src/amake.f) (MAKESURF, MAKEBODY).
