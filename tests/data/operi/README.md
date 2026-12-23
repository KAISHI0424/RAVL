# OPER `I` between two trims (T776)

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `plane`
sample with the keystrokes in `<name>.keys`, one session per file:

```
cd reference/avl-3.52/runs
for k in ../../../tests/data/operi/*.keys; do
  GFORTRAN_UNBUFFERED_ALL=y <avl> plane.avl < $k > ${k%.keys}.log
done
```

- `plane-x-i-x`: X on run case 1 (CL 0.39051), then CL 0.8 and X (from the
  first trim's state), then `I` (ALFA, BETA, WROT, DELCON and DELDES set to
  zero) and X again.
- `plane-fresh`: CL 0.8 and X, from AVL's zero start.

The third X of `plane-x-i-x` prints the same steps and FT as `plane-fresh`,
byte for byte; its second X takes other steps to the same state.
`crates/volar-aero/tests/trim_clear_state.rs` replays the sessions.
