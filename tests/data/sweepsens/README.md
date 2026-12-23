# Sensitivity columns (T804)

`plane.csv` is the CSV of `crates/volar-aero/tests/sweep_sensitivity_columns.rs`'s
sweep on `reference/avl-3.52/runs/plane.avl` (no run file): alpha 0 and
3, WING section 2's chord 0.6 and 0.7, the columns CL, Cm and Cma, and
their sensitivities to Sref and WING's ANGLE (`d(CL)/d(Sref)`, ...). It is
pinned with glibc's math library; `VOLAR_UPDATE_SNAPSHOTS=1` rewrites it.
