# Clamps on the O menu's core sizes (T783)

`vanilla-o.log` is plain AVL 3.52 (`tools/build_avl.sh`) on the `vanilla`
sample with the keystrokes in `vanilla-o.keys`, one session:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> vanilla.avl < ../../../tests/data/coreclamp/vanilla-o.keys \
  > ../../../tests/data/coreclamp/vanilla-o.log 2>&1
```

It enters OPER's `O` menu and types 26 `CC`, `CW` and `CS` items, each
with its value on the line: out of range, the infinities, NaN of each
sign and ordinary values. AVL lists the menu, with the three core sizes,
on entry and after each item. What it stores (aoper.f, `OPTGET`):
`CC` in [0, 5], `CW` in [0, 10], `CS` with its sign and size at most 5.
A NaN becomes the upper limit (gfortran's `MIN(5.0, NaN)` is 5), and `CS`
takes the NaN's sign (`cs -nan` stores -5). The log ends with gfortran's
note that the invalid-operation flag is set.
`crates/volar-aero/tests/core_clamp.rs` checks `volar_aero::clamp_core`
against every listed value.
