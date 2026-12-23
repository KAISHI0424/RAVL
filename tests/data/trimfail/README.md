# Trim failures (T753)

`plane.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `plane` sample
with the keystrokes in `plane.keys`:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> plane.avl < ../../../tests/data/trimfail/plane.keys \
  > ../../../tests/data/trimfail/plane.log
```

Four executions in one session: CL 60 (alpha too large), a rolling moment
of 5 by the roll rate with the aileron fixed (roll rate too large), a yawing
moment of 5 by the yaw rate with the rudder fixed (yaw rate too large), and a
case that converges. `crates/volar-aero/tests/trim_failures.rs` replays it.
