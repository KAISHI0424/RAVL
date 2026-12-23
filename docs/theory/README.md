# VOLAR theory pages

These pages explain the physics behind VOLAR and check it against textbook theory, not only against AVL's own output. They are part of the Phase 8b theory cross-check ([plan](https://claude.ai/artifact/LKEdop9YB3QNMyMJRbh3Zr)).

Every page follows [the page template](template.md). The test `crates/volar-testdata/tests/theory_docs.rs` checks that each page has the template's sections in order and that every relative link points to a file that exists.

## Code

The textbook formulas live in the test-only crate [`volar-theory`](../../crates/volar-theory/src/analytic.rs), each citing its source. Its tests compare VOLAR's ported routines with those formulas.

## Pages

| Page | Topic | Fortran it covers |
|---|---|---|
| [Input files and units](input-files-and-units.md) | Geometry axes, units, reference quantities, coefficient definitions, mass file | `ainput.f`, `amass.f`, `atpforc.f`, `aero.f` |
| [The horseshoe vortex and the Biot-Savart law](horseshoe-vortex.md) | Velocity of AVL's horseshoe vortex, vortex core, Prandtl-Glauert, images | `aic.f` (VORVELC, VVOR) |
| [Vortex spacing: SPACER and CSPACER](vortex-spacing.md) | Equal, cosine and sine spacing, where vortices and control points sit, AVL's truncated pi, plotted from the ports | `sgutil.f` (SPACER, CSPACER), `amake.f` (MAKESURF) |
| [Sections and strips](strips.md) | SCALE, TRANSLATE, ANGLE, Ainc, Nspan per section and the spacing fudge; plot of the b737 wing's strips | `amake.f` (MAKESURF) |
| [Control surfaces](control-surfaces.md) | Hinge line, default hinge vector, `YDUPLICATE` images and `SgnDup`, deflected normals as a rotation by atan(δ) | `amake.f` (MAKESURF, SDUPL, ENCALC), `asetup.f` |
| [The CD(CL) profile-drag polar](cdcl-drag-polar.md) | AVL's two-parabola profile-drag polar with stall rise, plotted for every sample polar | `cdcl.f` (CDCL) |
| [Image planes and ground effect](image-planes.md) | y and z images in VVOR, solid walls and constant-pressure planes, ground effect against Wieselsberger with a plot from fresh solves, the cross-component core | `aic.f` (VVOR) |
| [Induced drag: Trefftz plane and near field](induced-drag.md) | Trefftz-plane drag and span efficiency against Munk's bound, near field against far field, the coarse-mesh e above 1, with a convergence plot from fresh solves | `atpforc.f` (TPFORC), `aero.f` (SFFORC) |
| [Wall and tunnel corrections](tunnel-corrections.md) | Side walls, floor and ceiling, ground and free surface as image rows, 2D limits against lumped-vortex references, Richardson in 1/N, with a convergence plot from fresh solves | `aic.f` (VVOR) |
| [Interference between two-dimensional plates](plate-interference.md) | Biplane, stagger, tandem, ground and free surface for two plates against a lumped-vortex reference, with a plot of the lift split against stagger from fresh solves | `aic.f` (VVOR), `aero.f` (SFFORC) |
| [AVL's near-field force: free stream, induced drag and the bend force](induced-force.md) | Near-field force split by velocity part, body-x induced drag, the 1/cos β Trefftz CL at sideslip, the normal force at bends and junctions | `aero.f` (SFFORC), `atpforc.f` (TPFORC) |
| [The flow a body induces at the wing: slender-body theory](body-field.md) | AVL's source and doublet line against integrated slender-body theory at the bd and supra surfaces, the 2D cylinder and point-doublet limits, body velocity left out of the surface forces | `aic.f` (SRDSET, SRDVELC), `asetup.f` |
| [Validation against theory and data](validation.md) | Generated page: every case of `reference/theory/validation/` solved and compared with its published value and band (T1048) | none (VOLAR's own runner) |

Plots (`*.svg`) are written by `cargo run -p volar-theory --bin theory-plots`; a test fails if a committed plot is out of date.

## Rules for a page

- Start each formula with the source that gives it (book, edition, equation) and the AVL routine and line that uses it.
- When VOLAR matches AVL but not the theory, record it under "Differences found" as AVL behaviour. VOLAR keeps matching AVL; the page explains the gap.
- Every claim a test can check names that test under "Checks".
