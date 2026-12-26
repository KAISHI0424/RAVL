# AVL's listings of the smallest models (T3122)

`pod.avl` is a body and no surface; `plate.avl` is a surface of one strip and
one vortex element, with a flap. Plain AVL 3.52 (`tools/build_avl.sh`) was
started in a folder holding the model (and `pod.dat`), with the keystrokes in
the `.keys` file; the `.log` is the terminal text:

```
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> pod < pod.keys > pod.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plate < plate.keys > plate.log
```

OPER, alpha 4 and beta 3 degrees (and the flap at 5), `X`, then `FT`, `ST`,
`SB`, `FS`, `FN`, `FE`, `FB`, `HM` and `VM`, each to a file (`pod/ft.lst` ...).

AVL has no trouble with either model. The body alone has no lift, so the
neutral point in `pod/st.lst` is stars (a number past the field's width,
from a lift slope that is round-off). `crates/volar-aero/tests/empty_strips_listings.rs` replays the
sessions.
