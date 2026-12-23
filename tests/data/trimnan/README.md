# Trim with a NaN or infinite target (T760)

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `plane`
sample with the keystrokes in `<name>.keys`, one session per file:

```
cd reference/avl-3.52/runs
for k in ../../../tests/data/trimnan/*.keys; do
  GFORTRAN_UNBUFFERED_ALL=y <avl> plane.avl < $k > ${k%.keys}.log
done
```

- `plane-cl-nan`, `plane-cl-inf`, `plane-cl-minf`: alpha driven by a CL of
  NaN, +Inf or -Inf (gfortran reads `NaN`, `Inf` and `-Inf`).
- `plane-alpha-nan`: alpha set directly to NaN.
- `plane-d1-nan`: the aileron held by its own deflection, NaN.
- `plane-recover`: a CL of NaN, then a CL of 0.5, then every control held by
  its own deflection of 0, then alpha set directly to 2, in one session.

Every X prints 20 steps of NaN and "Trim convergence failed": the NaN
target makes the Newton system NaN, and once the state is NaN it stays NaN
(EXEC sets only the five flight variables directly, so a NaN deflection
never leaves the Newton update). `crates/volar-aero/tests/trim_nan.rs`
replays the sessions.
