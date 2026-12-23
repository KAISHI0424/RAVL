# Trim with a singular Newton system (T767)

`plane-g0.avl` is AVL's `plane` sample with the aileron's gain set to 0 on
both sections (`CONTROL aileron 0.0 ...`), so the aileron moves nothing.
`plane-g0.log` is plain AVL 3.52 (`tools/build_avl.sh`) on it with the
keystrokes in `plane-g0.keys`: alpha driven by a CL of 0.5 and the aileron
by the rolling moment.

```
cd tests/data/trimsing
GFORTRAN_UNBUFFERED_ALL=y <avl> plane-g0.avl < plane-g0.keys > plane-g0.log
```

The aileron's column of the Newton system is zero, so AVL's `LUDCMP`
divides by zero: the first step prints NaN for alpha, beta and the rates
and -Infinity for the aileron, the state turns NaN, and after 20 NaN steps
AVL prints "Trim convergence failed" (with `IEEE_DIVIDE_BY_ZERO`
signalling). `crates/volar-aero/tests/trim_singular.rs` pins this log and
VOLAR's outcome.
