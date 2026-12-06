# Fortran probes

Small Fortran programs that call individual AVL routines and print their results
with 17 significant digits, so RAVL's Rust ports can be compared with the Fortran
itself on many inputs, including edge cases.

- `src/<name>.f90`: one probe (or `src/<name>.f` in fixed form, for probes that
  `INCLUDE 'AVL.INC'` to reach AVL's common blocks). Its `! needs:` line lists the AVL source files it
  links (from `reference/avl-<version>/src/`). A `! needs-nodp:` line lists files
  that AVL's Makefile compiles without `-fdefault-real-8` (the bundled LAPACK in
  `matrix-lapacksubs.f`). Probes may share code through an `include`d
  `src/<name>.inc` file (for example `lu_driver.inc`). Input data a probe reads
  (such as the GETFLT test lines) lives in `data/`, with the script that made it:
  `data/gen_<name>.py` writes `data/<name>.txt`. `gen_inputs.sh` reruns every such
  script; the reference CI job does that too and fails if an input changes.
- `build.sh`: compiles every probe with the reference build's flags
  (`gfortran -O -fomit-frame-pointer -fdefault-real-8`) into
  `reference/build/probes/` (git-ignored).
- `run.sh`: builds and runs every probe (from the AVL sample folder
  `reference/avl-<version>/runs/`, so probes can open sample files by name),
  writing `tests/data/probes/<name>.txt`.
  These outputs are committed; Rust tests read them with
  `ravl_testdata::probe_rows`.

The reference CI job reruns `run.sh` and fails if any committed output changes.

## Adding a probe

1. Write `src/<name>.f90` with a `! needs:` line and `#` comment lines describing
   the columns. Print numbers with `ES25.16E3`, one call per row, and cover edge
   cases (zero, negative, symmetric, degenerate, very large and very small values).
2. Run `tools/probes/run.sh` (needs gfortran: `tools/build_avl.sh` installs it).
3. Commit the probe and its output together.
