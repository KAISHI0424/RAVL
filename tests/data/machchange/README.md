# Mach number changes inside one session (T778)

`b737-mach.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `b737`
sample with the keystrokes in `b737-mach.keys`:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> b737.avl \
  < ../../../tests/data/machchange/b737-mach.keys \
  > ../../../tests/data/machchange/b737-mach.log
```

It executes run case 1 at its Mach number 0.7 and prints the ST, sets Mach
0.5 in the `M` menu (`mn 0.5`) and does the same, then sets Mach 0.7 again
and does it a third time. `EXEC` notices each change (`MACH` against
`AMACH`) and rebuilds the influence matrices, the bodies' setup and the
velocity matrices (`LAIC`, `LSRD`, `LVEL`). The first and third FT and ST
are the same but for the signs of round-off zeros.
`crates/volar-aero/tests/trim_mach_change.rs` replays the session.
