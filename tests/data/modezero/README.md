# SYSMAT and APPMAT refusals (T858)

`zero.avl` and `zero.mass` are copies of the `plane` sample; `zero.run`
holds plane's run case three times: case 2 with zero velocity and mass,
case 3 with zero Ixx and Iyy and a negative Izz. `zero.log` is plain AVL
3.52 (built by `tools/build_avl.sh`) run in this folder with the keystrokes
in `zero.keys` (MODE: `S` on case 1, `S` on case 2, `SC` on case 3):

```
cd tests/data/modezero
GFORTRAN_UNBUFFERED_ALL=y <avl> zero < zero.keys > zero.log
```

Cases 2 and 3 are refused with SYSMAT's and APPMAT's messages, and `S`/`SC`
then print the matrices of case 1 again (MODE keeps its arrays).
`crates/volar-dyn/tests/sysmat_refusals.rs` reads the log.
