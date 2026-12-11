# OPER's X past a failed trim, recorded (T978)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl plane` in a copy
of `reference/avl-3.52/runs`, with the keystrokes in
`plane-xfail.keys`; the `.log` is the terminal text:

```
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-xfail.keys > <here>/plane-xfail.log
```

OPER: alpha trimmed to CL 6 (the wing cannot reach it), `X`, `FT`,
alpha set to 0, `X`, alpha trimmed to CL 0.5, `X`, a blank line out of
OPER, `quit`.

AVL prints three steps and "Cannot trim.  Alpha too large.  a =
99.591151496369264", shows the prompt only (label 810, no menu),
answers `FT` with "* Execute flow calculation first!" (no solution),
then solves alpha 0 from the state the failure left (CLtot 0.40520)
and trims to CL 0.5. (Trimming to CL 0.5 straight from the failed
state fails too in AVL, at alpha near 150 degrees, with steps whose
round-off parts are too noisy to compare; hence the `a a 0` case.)
`crates/ravl-aero/tests/oper_x_fail.rs` replays it with `oper_session`.
