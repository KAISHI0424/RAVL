# Trim at a sideslipped state (T764)

One AVL 3.52 session per sample (`vanilla`, `bd`), started from run case 1
of the sample's own `.run` file, with the keystrokes in `<case>.keys`:

1. T390's state, every variable set directly (alpha 4, beta 4 deg,
   pb/2V 0.05, rb/2V 0.03, the rudder at 5 deg);
2. beta driven by the yawing moment and the rudder by the side force;
3. alpha driven by a CL of 0.5 as well.

`<case>.log` is plain AVL (`tools/build_avl.sh`); `<case>-probe.txt` holds
the `XSTATE`, `XDELCON` and `XROW` lines of the same session run by the
EXEC probe (`tools/probes/exec/`, print statements only), every iteration's
state and Newton system in full precision:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y <avl> vanilla.avl < ../../../tests/data/trimbeta/vanilla.keys \
  > ../../../tests/data/trimbeta/vanilla.log
GFORTRAN_UNBUFFERED_ALL=y ../../build/avl-exec-3.52/bin/avl vanilla.avl \
  < ../../../tests/data/trimbeta/vanilla.keys | python3 -c \
  "import re,sys; [print(m.group(0)) for l in sys.stdin for m in [re.search(r' X(STATE|DELCON|ROW)\b.*', l.rstrip())] if m]" \
  > ../../../tests/data/trimbeta/vanilla-probe.txt
```

(the probe's first `XSTATE` of each X follows the OPER prompt on the same
line, so the lines are cut out of each line rather than matched at its
start). bd converges only linearly in step 2: its Jacobian misses the
`CDREF` term of the side-force row (T334). `crates/volar-aero/tests/trim_sideslip.rs`
replays both sessions.
