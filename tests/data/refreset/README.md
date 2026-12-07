# Moving the CG inside one session (T777)

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `bd`
sample with the keystrokes in `<name>.keys`, one session per file:

```
cd reference/avl-3.52/runs
for k in ../../../tests/data/refreset/*.keys; do
  GFORTRAN_UNBUFFERED_ALL=y <avl> bd.avl < $k > ${k%.keys}.log
done
```

Both execute run case 1 (X_cg 3.4) and print its ST to the screen, move
X_cg to 3.0, execute again and print the ST again.

- `bd-m`: X_cg moved in the `M` menu (`PARMOD`, `x 3.0`), which sets only
  the run case's value. `LSRD` stays true, so the bodies' setup keeps the
  reference point 3.4 (the quirk T098 found in the reference sessions).
- `bd-re`: X_cg moved in OPER's `RE` menu (`x 3.0`), which also sets
  `LSRD` false: the bodies' setup is rebuilt about 3.0.

The second STs differ in the rate derivatives (CLq, CDq, Cmq by about 1e-3,
Clr, Cnr) and the spiral parameter only.
`crates/ravl-aero/tests/trim_reference_reset.rs` replays the sessions.

AVL slip seen in the source (aoper.f, `RE`): the `Y` item given with its
value (`y 0.1`) stores it in `ZREF`; `EXEC` reads X, Y and Z back from the
run case, so the only effect is the rebuilt setup.
