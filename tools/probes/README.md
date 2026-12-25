# Fortran probes

Small Fortran programs that call individual AVL routines and print their results
with 17 significant digits, so VOLAR's Rust ports can be compared with the Fortran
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
  `volar_testdata::probe_rows`.

The reference CI job reruns `run.sh` and fails if any committed output changes.

## Adding a probe

1. Write `src/<name>.f90` with a `! needs:` line and `#` comment lines describing
   the columns. Print numbers with `ES25.16E3`, one call per row, and cover edge
   cases (zero, negative, symmetric, degenerate, very large and very small values).
2. Run `tools/probes/run.sh` (needs gfortran: `tools/build_avl.sh` installs it).
3. Commit the probe and its output together.

## Patched-AVL probes

Some AVL listings have no machine-readable form, so their numbers exist only
rounded in the text. A patched-AVL probe builds a copy of the pinned AVL whose
only change is the FORMAT statements of one output routine (ES23.15E3 for every
real number), runs AVL's own session, and saves the listing in full precision
under `reference/outputs/<case>/probe/`.

- `fsb/` (T714): OUTSTRPB, the `FSB` command (strip forces in body axes).
  `fsb/patch.py` edits the copy's `aoutput.f`; `fsb/run.sh vanilla plane bd
  b737 testdes supra` builds it in `reference/build/avl-fsb-<version>/`
  (git-ignored) and writes `reference/outputs/<case>/probe/fsb-1.txt`.
  `crates/volar-aero/tests/fsb_probe.rs` checks that its numbers, rounded as
  OUTSTRPB prints them, give AVL's `text/fsb-1.txt` byte for byte.
  `--state s` runs the sideslipped state (`fsb-s.txt`, T745) and
  `--state 2` run case 2 of a fresh session (`fsb-2.txt`, bd and supra, T1595).
- `exec/` (T334): EXEC's Newton system. Unlike `fsb/`, `exec/patch.py` adds
  print statements (no FORMAT is changed) to the copy's `aoper.f`: before each
  `LUDCMP`, the state the system was built at and every row's `VRES` and
  `VSYS` in ES24.15E3. `exec/run.sh vanilla plane bd b737 testdes supra`
  builds it in `reference/build/avl-exec-<version>/` and runs OPER, 1, X; the
  printed lines go to `tests/data/probes/exec/<case>-1.txt` (not under
  `reference/`, since they are a probe's output, not a listing of AVL's).
  `crates/volar-aero/tests/newton_system.rs` rebuilds every iteration's system.
  `--opt r` (T754) and `--opt a` (T755) first toggle OPER's option R (rates in
  body axes) or A (geometric axes) and write `<case>-1-r.txt` or `<case>-1-a.txt`.
  `--deldes "v1 v2 ..."` (T765) first gives the design variables those changes
  (OPER's `DE`), `--set "a c 0.6;..."` adds OPER lines before `X`, and the
  lines go to `<case>-1-g.txt`.

## stagetime (T996)

`tools/probes/stagetime/run.sh <case> [nrep]` builds `stagetime.f` (its
own build, like tools/solverdump) and prints AVL's wall and CPU seconds per
solver stage of `<case>`: the AIC, its factoring, the bodies' setup, the
velocity matrices, the unit solutions, and GAMSUM, VELSUM, AERO per call.
`b737.txt` beside it holds one run; docs/performance.md sets it next to
VOLAR's `solve_chain_b737` benchmark.

## rg (T1018)

`tools/probes/rg/run.sh` builds `rg.f` against the reference build's
`libeispack.a` (as the reference build compiles EISPACK: `-O2
-fomit-frame-pointer`, double precision) and runs AVL's EISPACK `RG` on
the matrices of `tests/data/probes/rg/matrices.txt`, writing their
eigenvalues in RG's order to `tests/data/probes/rg/rg.txt` (see its
README). `crates/volar-dyn/tests/eispack_rg.rs` checks VOLAR's port of
`BALANC`, `ELMHES` and `HQR` against it bit for bit.
