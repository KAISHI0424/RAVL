# Setting the baseline drag inside one session (T782)

`bd-re-cd.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `bd` sample
with the keystrokes in `bd-re-cd.keys`, one session:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> bd.avl < ../../../tests/data/cdreset/bd-re-cd.keys \
  > ../../../tests/data/cdreset/bd-re-cd.log
```

It executes run case 1 (`CDo` 0.017 from bd.run) and prints its ST, sets
`CDo` to 0.03 in OPER's `RE` menu (`cd 0.03`, value on the line), executes
and prints the ST again, then sets 0.05 (`cd`, then the value at AVL's
prompt "Added CD0 profile drag") and does the same.

The `CD` item sets only `PARVAL(IPCD0)`; AVL resets no setup (unlike the
`X`, `Y` and `Z` items, `tests/data/refreset/`). Only CXtot, CZtot, CDtot
and CDvis change in the STs. Each later X takes one Newton step from the
converged state. `crates/volar-aero/tests/trim_cdref.rs` replays the session
with `Session::set_cdref`.
