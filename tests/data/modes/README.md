# MODE's S and SC commands, recorded (T923)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl <sample>` in a
fresh copy of `reference/avl-3.52/runs` (no `.sys` files in it), with
the keystrokes in `<name>-s.keys`; the `.log` is the terminal text:

```
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-s.keys > <here>/plane-s.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < <here>/supra-s.keys > <here>/supra-s.log
```

The `.sys` files are what AVL left in the folder, renamed:

- `plane-s`: MODE, `S` (EXEC from the run case's angles and rates, the
  setup messages, SYSMAT's system) with a blank file name, `SC
  plane.sys` (APPMAT's system, a new file: back to the menu), `S
  plane.sys` answered `n` (not overwritten), `SC plane.sys` answered `y`
  (overwritten: `plane-s.sys`), `S nodir/x.sys` ("* File OPEN error").
- `supra-s`: MODE, `S` on all five run cases with blank names, `SC` with
  a blank name for case 1 and `supra.sys` for case 2 (`supra-s.sys`;
  cases 3 to 5 are not run), then run case `2` and `S` again.

`crates/ravl-aero/tests/mode_s.rs` replays them with
`mode_session_with_files` and OPER's solver.
