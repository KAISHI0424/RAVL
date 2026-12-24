# OPER's `CPOM`: surface pressures on the thick outer surface

Recorded with the pinned AVL 3.52 (`reference/build/avl`) in a fresh copy of
`reference/avl-3.52/runs`: `OPER`, `X`, `CPOM`, which writes `cpoml.dat`.

- `section-indices.txt`: from the `cpoml.dat` of all 55 samples and of
  `files/many.avl`: `sample NAME SURFACES`, then for each surface
  `component strips-along-the-span vortices-along-the-chord IMAGS :` and the
  section indices.
- `NAME.dat`: the whole `cpoml.dat` of 28 samples and of `files/many.avl`.
  Every kind of sample is here; the ones left out (b737, d81t, hers-gp10,
  supra-big, ...) differ only in size or repeat one of these.
- `files/many.avl`: nine sections, one interval without strips, an image, a
  surface written right to left and one with a single strip.
- `files/part-range.avl`: a surface with part of its airfoil's x range, for
  which AVL refuses the command.
- `sessions/`: whole sessions with `CPOM` (`.keys` typed, `.log` printed,
  `.dat` the last `cpoml.dat`; none for the refused one).
- `pivots/`: OPER `X`, `A A 3`, `X`, with and without a `CPOM` in between:
  AVL's second solution differs (docs/avl-session-state.md).
