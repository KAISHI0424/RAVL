# The top-level MASS, recorded (T1547)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl plane` in a copy
of `reference/avl-3.52/runs`, with the keystrokes in `plane-mass.keys`;
the `.log` is the terminal text:

```
cp -r reference/avl-3.52/runs /tmp/marec && cd /tmp/marec
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-mass.keys > <here>/plane-mass.log
```

`MASS supra.mass` ("Mass distribution read ...", MASSHO in supra's kg
and m, APPGET and APPSHO for plane's geometry in those units, the MSET
hint), `MSHO`, OPER `M` (the run case keeps plane.run's values, shown in
the new units), `MSET 0`, OPER `M` (supra's mass), `MASS missing.mass`
(open error), `MASS` asked with the last name and a blank answer (open
error again), `quit`. `crates/ravl-cli/tests/replay.rs` replays it byte
for byte.

`bad.mass` is plane.mass with two rows AVL skips appended (one with `abc`
for a number, one `x`). `plane-badmass.keys` / `plane-badmass.log`
(T1548), recorded the same way with `bad.mass` in the folder: `MASS
bad.mass` prints MASGET's "* Bad data line" message for each (the line's
first 80 characters, padded), then reads the rest; `MSHO`, `quit`.
