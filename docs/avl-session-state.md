# AVL session state that VOLAR does not carry over

AVL keeps its geometry and solver arrays in common blocks for the whole
program run. Some of them are not cleared when a new file is loaded, so a
result can depend on what was loaded before. VOLAR builds each model from
its files alone, so its result is always the one AVL gives when the file
is the first one loaded.

## Control data after a second `LOAD` (T266)

MAKESURF and SDUPL set a strip's hinge axis (`VHINGE`) and its elements'
deflection factors (`DCONTROL`) only for the control variables declared so
far in the file. A surface built before a control variable is declared
keeps that variable's data from the previously loaded file.

Recorded in `tests/data/secondload` (both files have the same wing and
stab; `a.avl` puts a control `flap` on the wing, `b.avl` a control
`elevator` on the stab, declared after the wing is built):

| Session | CLtot | CDind | Cmtot | CXtot | e |
|---|---|---|---|---|---|
| `LOAD b.avl` alone | 0.43932 | 0.0108143 | -0.62800 | 0.01219 | 0.5118 |
| `LOAD a.avl`, then `LOAD b.avl` | 0.88904 | 0.0248241 | -0.47456 | 0.02174 | 0.8767 |
| VOLAR with `b.avl` | 0.43932 | 0.0108143 | -0.62800 | 0.01219 | 0.5118 |

All at alpha 3 degrees with the elevator at 10 degrees (OPER `X`, then
`FT`). In the two-load session the elevator also deflects the wing as
a's flap, so the lift doubles. `crates/volar-aero/tests/second_load.rs`
replays the `b.avl` session through VOLAR's OPER and pins all three rows.
