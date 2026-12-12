# MODE's N and C commands, recorded (T922)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl <sample>` in a
copy of `reference/avl-3.52/runs`, with the keystrokes in `<name>.keys`;
the `.log` is the terminal text (the root-locus plot needs X):

```
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-nc.keys > <here>/plane-nc.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-sn.keys > <here>/plane-sn.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < <here>/supra-n.keys > <here>/supra-n.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < <here>/supra-skip.keys > <here>/supra-skip.log
```

- `plane-nc`: MODE, `N` (EXEC with 10 iterations, setup messages, three
  steps, the eight modes), then `C` (APPMAT's approximate system from the
  trimmed state: one step of round-off, other modes).
- `plane-sn` (T1185): MODE, `S` (EXEC from the run case's angles and
  rates: three steps, SYSMAT's system) with a blank file name, then `N`
  (EXEC from S's trimmed state: one round-off step) and `C`.
- `supra-n`: MODE, `N` on all five run cases, then run case `2` and `N`
  again.
- `supra-skip`: OPER drives run case 2's beta by CL (alpha already is),
  then MODE on all cases (`0`) and `N`: "** Skipping ill-posed run case"
  for case 2, modes for 1, 3, 4, 5.

`crates/ravl-aero/tests/mode_nc.rs` replays them with `mode_session` and
OPER's solver.
