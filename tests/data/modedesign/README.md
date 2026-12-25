# MODE after OPER's DE command, recorded (T2986)

`tools/sysdump/run.sh --design "1 1.5" supra`: AVL 3.52 with print
statements only (`tools/sysdump/patch.py`) started on the supra sample in a
fresh copy of `reference/avl-3.52/runs`, with the keystrokes in
`supra.keys`. OPER's `DE` sets design variable 1 (twist) to 1.5, `X` runs
each of the five run cases, then MODE's `S` and `SC` build each case's
system.

`supra.txt` has the rows of `reference/outputs/<case>/sys.txt`
(`volar_testdata::parse_sys` reads it). Its states are not those of supra's
own `sys.txt`: MODE's `EXEC` keeps the design variables OPER set
(`DELDES`), so a mode is about the twisted wing's trim.

`crates/volar-cli/tests/modes_design.rs` compares `volar modes --design`
with it.
