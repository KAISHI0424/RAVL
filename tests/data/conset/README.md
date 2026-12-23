# Shared-constraint session (T333)

`plane-shared.log` is plain AVL 3.52 (built by `tools/build_avl.sh`) run on
the `plane` sample with the keystrokes in `plane-shared.keys`:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> plane < ../../../tests/data/conset/plane-shared.keys \
  > ../../../tests/data/conset/plane-shared.log
```

The session drives beta by CL (alpha already is), so the run case shares
a constraint. `X` still executes (AVL never sets the `LCERR` flag it
tests) and fails to trim; `XX` refuses the case with its three-line
message. `crates/volar-geom/tests/constraint_check.rs` reads the log.
