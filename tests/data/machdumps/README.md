# vanilla at other Mach numbers (T363)

Copies of `reference/avl-3.52/runs/vanilla.avl` (and its airfoil file
`sd7037.dat`) whose header Mach is 0.3, 0.6 and 0.8 instead of 0. Their
solver dumps are `reference/outputs/vanilla-m03`, `-m06` and `-m08/solver.txt`,
written by `tools/gen_solver_dumps.sh` (which passes these paths to
`tools/solverdump/run.sh`). `volar_testdata::MACH_CASES` names them, and the
solver checks (AIC, unit solutions, GAMSUM, VELSUM, forces) run on them as
on the other `EXTRA_SOLVER_CASES`, so Prandtl-Glauert is checked through
the whole chain.
