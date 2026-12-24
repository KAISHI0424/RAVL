# OPER's `CPOM`: surface pressures on the thick outer surface

Recorded with the pinned AVL 3.52 (`reference/build/avl`) in a fresh copy of
`reference/avl-3.52/runs`: `OPER`, `X`, `CPOM`, which writes `cpoml.dat`.

- `section-indices.txt`: from the `cpoml.dat` of all 55 samples and of
  `files/many.avl`: `sample NAME SURFACES`, then for each surface
  `component strips-along-the-span vortices-along-the-chord IMAGS :` and the
  section indices.
- `files/many.avl`: nine sections, one interval without strips, an image, a
  surface written right to left and one with a single strip.
- `files/part-range.avl`: a surface with part of its airfoil's x range, for
  which AVL refuses the command.
