# Moving the CG inside one session (T777)

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `bd`
sample with the keystrokes in `<name>.keys`, one session per file:

```
cd reference/avl-3.52/runs
for k in ../../../tests/data/refreset/*.keys; do
  GFORTRAN_UNBUFFERED_ALL=y <avl> bd.avl < $k > ${k%.keys}.log
done
```

`bd-m` and `bd-re` execute run case 1 (X_cg 3.4) and print its ST to the screen, move
X_cg to 3.0, execute again and print the ST again.

- `bd-m`: X_cg moved in the `M` menu (`PARMOD`, `x 3.0`), which sets only
  the run case's value. `LSRD` stays true, so the bodies' setup keeps the
  reference point 3.4 (the quirk T098 found in the reference sessions).
- `bd-re`: X_cg moved in OPER's `RE` menu (`x 3.0`), which also sets
  `LSRD` false: the bodies' setup is rebuilt about 3.0.

The second STs differ in the rate derivatives (CLq, CDq, Cmq by about 1e-3,
Clr, Cnr) and the spiral parameter only.
`crates/volar-aero/tests/trim_reference_reset.rs` replays the sessions.

- `bd-re-y`: OPER's `RE` menu given `y 0.1`, `y 0.2`, then `x 3.0`, each
  followed by AVL's reference table. AVL slip (aoper.f, `RE`): the `Y`
  item given with its value on the line reads it into `ZREF` and stores
  the routine's unset local `YREF` as the run case's Y, so the table shows
  `Y ref: 0.68995-309` (stack garbage) and `Z ref` unchanged. VOLAR's
  `Session::set_reference` takes the point as given and does not copy this.
