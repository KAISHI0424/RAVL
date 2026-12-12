# MODE's W command, recorded (T924)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl <sample>` in a
fresh copy of `reference/avl-3.52/runs` (no `.eig` files in it), with
the keystrokes in `<name>.keys`; the `.log` is the terminal text:

```
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-w.keys > <here>/plane-w.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-before-n.keys > /dev/null
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < <here>/supra-w.keys > <here>/supra-w.log
```

The `.eig` files are what AVL left in the folder, renamed:

- `plane-before-n.eig`: `plane.eig` after MODE, `W` with the default
  name before any `N` (the three header lines only).
- `plane-w.eig`, `other-w.eig`: `plane.eig` and `other.eig` after
  `plane-w`: `W` before `N` (writes the header), `W` again with `n` to
  the overwrite question ("Eigenvalues not saved."), `N`, `W` with `y`
  (overwrites `plane.eig`), `W other.eig` (new file), `W` with a blank
  answer to the question (overwrites), `W nodir/x.eig` (no such folder:
  nothing printed), `W` again (the failed name is the default now), and
  `W other.eig` answered `No` (not saved).
- `supra-w.eig`, `supra2-w.eig`: `supra.eig` and `supra2.eig` after
  `supra-w`: `N` on all five run cases, `W` (all cases), run case `2`,
  `W supra2.eig` (case 2 only).

`crates/ravl-aero/tests/mode_w.rs` replays them with
`mode_session_with_files` and OPER's solver.
