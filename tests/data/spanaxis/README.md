# OPER's O menu S item: the spanwise axis (T786)

Plain AVL 3.52 (`tools/build_avl.sh`), one session per file, run from
`reference/avl-3.52/runs`:

```
GFORTRAN_UNBUFFERED_ALL=y <avl> supra.avl < ../../../tests/data/spanaxis/swept-s.keys \
  > ../../../tests/data/spanaxis/supra-s.log 2>&1
GFORTRAN_UNBUFFERED_ALL=y <avl> b737.avl < ../../../tests/data/spanaxis/swept-s.keys \
  > ../../../tests/data/spanaxis/b737-s.log 2>&1
GFORTRAN_UNBUFFERED_ALL=y <avl> vanilla.avl < ../../../tests/data/spanaxis/clamp-s.keys \
  > ../../../tests/data/spanaxis/vanilla-clamp.log 2>&1
```

`swept-s.keys` executes run case 1, prints `FT` and `FS`, enters the `O`
menu, types `s 0.5`, and executes and prints run case 1 again. AVL stores
`SAXFR = MAX(0, MIN(1, x))`, calls `ENCALC` and `AERO`, and resets none of
`LAIC`, `LVEL`, `LSRD`. The totals print the same digits; the strips'
`cl_norm` column moves where a strip's leading and trailing bound legs
differ. `clamp-s.keys` types -1, 2, NaN of each sign, the infinities and
0.75; the menu lists 0, 1, 1, 1, 1, 0, 0.75 (the log ends with gfortran's
invalid-operation note). Vanilla's straight strips show no change at all,
so it is not used for the axis itself.

`crates/volar-aero/tests/span_axis.rs` checks VOLAR against these logs.
