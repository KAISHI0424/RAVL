# Merging pull requests into main

VOLAR's work runs as one branch and one pull request per task, and tasks
often build on each other, so pull requests form *stacks*: each one's
base is the head of the one below it. Kaishi's rules (CLAUDE.md,
"Reviews"):

- A pull request merges into `main` once its tests and CI are green on
  all three systems (Linux, Windows, macOS), with a merge commit (not a
  squash), in stack order.
- **One-step stack merge** (Kaishi, 2026-12-07): retarget every pull
  request of a stack to `main`, make the top branch hold every commit
  below it and the current `main`, and merge the top pull request once
  its CI is green on all three systems. GitHub then marks the lower pull
  requests merged, because their heads are inside the merged top. The top
  pull request's run covers them all.

## A merge train

Several stacks (and other threads' stacks) can ride one *train*: their
tops are chained so that the last branch holds them all and `main`, and
one pull request from that branch (base `main`) carries the whole train
through one CI run. The scripts in `tools/merge-train/` do the
mechanical part; each answers `--help`.

1. `open_prs.sh > /tmp/open_prs.tsv` lists the open pull requests
   (number, base, head, updated, draft).
2. `stacks.py /tmp/open_prs.tsv` groups them into stacks and prints each
   stack's top, root base and members bottom to top. Two pull requests on
   one head are reported as `BRANCHING`, and the stack follows the first
   one listed.
3. `train.py /tmp/open_prs.tsv 12,20 > TRAIN.tsv` writes the train file
   (tab separated: number, base, head), one row per pull request of each
   listed stack top's stack, bottom to top, the stacks in the order given
   (T1289). It refuses (exit 2) a number that tops no stack and a stack
   based on neither `main` nor an earlier top's head. With `--order 31,32`
   the pull requests on one head all go in, in that order (T1576).
4. `NOPUSH=1 cascade.sh TRAIN.tsv` merges `origin/main` into the first
   head, then each head into the next. Conflicts in `TASKS.md` are
   resolved by task ID (a `done` row wins, rows from both sides are
   kept, `resolve_tasks.py`); conflicts that only add `mod`/`use` lines or
   Cargo entries are resolved by `resolve_union.py` and then
   `cargo check`ed; `README.md`'s status table is regenerated. Any other
   conflict stops the script with exit 2 and the file names: resolve it in
   the work tree, commit, and restart from the next row with that head as
   `PREV`.
5. Add the train's own `TASKS.md` commit on a new top branch if needed,
   push only the top, and open one pull request with base `main`.
6. Retarget the lower pull requests to `main` (their remote heads stay
   ancestors of the top) and tell other threads to leave their branches
   alone until the train merges.
7. `ci_state.sh TRAIN.tsv` prints each pull request's state and the
   conclusion of its test jobs. Merge the top with a merge commit once
   Linux, Windows, macOS and the musl job are green.

## Things that went wrong before

- `cargo test --workspace` stops at the first failing test binary, so a
  red run can hide later failures; most red trains in December 2026 were
  only `readme_status` (README not regenerated after a `TASKS.md` merge).
  CI passes `--no-fail-fast` since December 25, so its log lists them all.
- A push to a pull request that conflicts with its base starts no
  workflow run.
- Windows checks out text files with CRLF; byte-for-byte test data is
  marked `-text` in `.gitattributes`.
- A macOS job takes about an hour on a big train.

## Testing the scripts

`tools/merge-train/selftest.sh` runs every script's `--help`, checks
`stacks.py` on `fixtures/prs.tsv`, and runs `cascade.sh` on a scratch
repository whose `TASKS.md` edits conflict (no network, no push, no
cargo). `crates/volar-xtask/tests/merge_train.rs` runs it (and
`shellcheck` when installed) on Linux.
