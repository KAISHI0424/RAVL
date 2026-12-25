# The coverage job: its time and its disk

The other jobs' times are in [ci-mac-jobs.md](ci-mac-jobs.md). The coverage
job (`.github/workflows/coverage.yml`) runs every test with LLVM's counters
in the code and gives a report. It is no gate.

## Measured on December 25, 2026

The job prints `df -h /` once its tests have ended. GitHub's Linux machine
had 145 GB of disk in both runs:

| Pull request | Tests | Whole job | Disk used after the tests | Free |
|--------------|-------|-----------|---------------------------|------|
| [#741](https://github.com/KAISHI0424/VOLAR/actions/runs/51775535957) | 111 min | 1 h 52 min | 67 GB (46%) | 79 GB |
| [#739](https://github.com/KAISHI0424/VOLAR/actions/runs/51719949896) | 165 min | 2 h 46 min | 67 GB (46%) | 79 GB |

So the disk no longer fills up (T2715 gave each test program a few shared
profiles instead of one a process; before, #734's job stopped on a full disk).
There is no line from before the tests, so the job's own part of the 67 GB is
not known.

The time is not steady: two runs earlier on the same day took 4 h 32 min and
4 h 39 min for the same tests, every program about 2.6 times as long.

## Why it is slow

With coverage each branch adds one to a counter, and a program's threads share
the counters without a lock. In the solver's innermost loops the cores then
take the same piece of memory from each other all the time. `volar solve
b737.avl --alpha 3`, built as the job builds it, on four cores:

| Solver threads | Time |
|----------------|------|
| 1 | 2.8 s |
| 4 | 10.1 s |

Without coverage four threads are the faster ones.
