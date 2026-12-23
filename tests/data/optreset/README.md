# Changing a vortex core size inside one session (T780)

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) with the
keystrokes in `<name>.keys`, one session per file:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> vanilla.avl < ../../../tests/data/optreset/vanilla-cw.keys > ../../../tests/data/optreset/vanilla-cw.log
GFORTRAN_UNBUFFERED_ALL=y <avl> bd.avl < ../../../tests/data/optreset/bd-m-cw.keys > ../../../tests/data/optreset/bd-m-cw.log
```

- `vanilla-cw`: run case 1 executed and its ST printed to the screen, then
  the `O` menu's `cw 0.5` (vortex core radius 0.5 strip widths instead of
  2), then run case 1 executed and printed again. The elevator trims to
  3.30050 instead of 8.49872.
- `bd-m-cw`: the same on bd, with X_cg moved to 3.0 in the `M` menu before
  the `O` menu. The `M` move alone keeps the bodies' setup about 3.4
  (`tests/data/refreset/bd-m`); `CW` sets `LAIC`, `LSRD` and `LVEL` false,
  so the second ST's body terms are about 3.0.

`crates/volar-aero/tests/trim_option_reset.rs` replays both sessions.
