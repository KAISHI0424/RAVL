# VOLAR: rules for Claude and other agents

VOLAR is a GPL-3.0 Rust port of MIT's AVL 3.52 (Drela and Youngren). Read `TASKS.md` before starting any work.

## Strict rules (never skip)

1. **One task at a time, easiest first.** Pick the easiest `[auto]` task in `TASKS.md` (smallest Size) whose status is `todo` and whose dependencies are `done`. Use judgment to keep the work flowing: prefer a task that unblocks others or continues a chain you are in. Follow and update the "Next up" list at the top of `TASKS.md`. Never pick a `[needs-you]` task. Those wait for Kaishi.
2. **Small changes only.** One task = one branch = one commit (or a few small ones). Do not refactor code outside the task's scope. Split a Size `L` task into smaller tasks before starting it.
3. **Test after every task.** Before marking a task `done`, run all of these and make sure they pass:
   ```
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Also run the task's own acceptance check (listed in `TASKS.md`), and wait for CI to be green on all three systems.
4. **Write strict tests.** Tests must fail if the code is wrong, not just show that it runs:
   - Compare ported routines with the Fortran itself (the reference outputs, or the probe programs in `tools/probes/`) on many inputs, including edge cases (zero, negative, symmetric, degenerate, very large and very small values).
   - Use the tightest tolerance that holds: about 1e-12 relative for numerics ported line by line, 1e-10 for geometry, 1e-6 for forces and derivatives, and exact text where AVL prints text.
   - Check every sample the reference data covers, not only one.
   - Parsers and writers: valid, invalid and edge-case input, with the exact warning or error, and a round trip where there is a writer.
   - Add property tests (`proptest`) wherever an invariant exists (round trips, symmetry, linearity, conservation).
   - Exact-match (bit for bit) tests against AVL's numbers can only hold with glibc's math library (Linux), because AVL's reference outputs were made there. On Windows and macOS such a test allows 1e-12 of the compared array's peak instead (`volar_testdata::exact_match_tol`). Kaishi approved this on 2026-12-07 (00:56 UTC) for every exact-match test, so it needs no new approval each time. Linux stays bit for bit. Gate such parts on `volar_testdata::GLIBC_MATH`, not on the operating system: the CI job `test off glibc (musl libm)` runs the tests with musl's math library, which rounds like Windows' and macOS'.
5. **Never weaken a test to make it pass.** No deleting, skipping, `#[ignore]`-ing, or loosening tolerances without Kaishi's approval. If a test fails and you can't fix it within the task, revert your change, mark the task `blocked` with the reason, and move on.
6. **Record the result.** Update the task's status in `TASKS.md` (`done`, with the date and branch, or `blocked`, with the reason) in the same commit.
7. **Porting map.** When porting Fortran, add a row to `docs/porting-map.md` linking the Rust item to the Fortran file and subroutine. Keep a short `// Ported from AVL 3.52 aic.f: VVOR` comment on ported functions.
8. **Do not change** `reference/` (the pinned AVL source and its reference outputs), the license, or CI rules except in a task that says so.
9. **No coding outside the task list** unless Kaishi asks for it.

## Reviews

- A task whose strict tests and CI pass is finished. Do not wait for Kaishi's review before moving on or adding tasks. Each task still gets its own pull request, which Kaishi can review at any time.
- Merging into `main`: Kaishi approved on 2026-12-06 that Claude merges its own pull requests into `main` once the strict tests and CI are green on all three systems. Merge in stack order, with merge commits (not squash), so stacked branches stay clean.
- One-step stack merges (Kaishi, 2026-12-07 00:56 UTC): a stack of pull requests may merge in one step. Retarget each of its pull requests to `main`, make sure the top branch holds every commit below it and the current `main`, and merge the top pull request once its CI is green on all three systems. GitHub then shows the lower pull requests as merged. The top pull request's run covers them all, so the lower ones need no run of their own.
- Mac checks GitHub drops (Kaishi, 2026-12-23 17:39 UTC): when a Mac job is cancelled with "The job was not acquired by Runner", re-run it as often as it takes, on any pull request, without asking. It must still pass before the merge. This is only for jobs that never started, not for a test that failed.
- Intel Macs for pull requests (Kaishi, 2026-12-25 04:38 UTC): a pull request's Mac jobs run on GitHub's Intel Macs, and `main`'s run on Apple chips after each merge (`docs/ci-mac-jobs.md`). After a merge, check `main`'s Mac jobs: re-run a dropped one, and fix a real failure before the next merge.

## Keeping the task list full

- `TASKS.md` must always hold **100 open tasks** (status `todo`, `doing` or `blocked`, including `[needs-you]` tasks).
- When finished tasks bring the count below 100, add new tasks right away (no review needed), continuing the numbering and following the roadmap phases, in a small pull request of its own. Then re-prioritise the "Next up" list.
- New tasks follow the same format: small, tagged `[auto]` or `[needs-you]`, with a Size, dependencies and a strict check.
- **No task should sit in the list for long.** If a task has stayed `todo` while 20 or more later tasks were finished, or keeps being passed over, split it into smaller tasks: give the parts new IDs and set the old task's status to `split (into Txxx–Tyyy)`.

## Work sessions

Work through the list continuously: pick the task → branch `task/Txxx-short-name` → implement → run the checks → update `TASKS.md` → commit → push → open a pull request. Stop only at a `blocked` task that blocks everything else, or when Kaishi says so. After a session, refresh the progress dashboard and post a summary listing what got done, what's blocked, and the `[needs-you]` items.

**Night shifts** (Kaishi's rule, 2026-12-06): while Kaishi sleeps, keep picking, solving, adding and splitting `[auto]` tasks under these rules, with strict tests, and merge green pull requests. Leave `[needs-you]` tasks and parked tasks (see "Next up" in `TASKS.md`) alone. Refresh the progress dashboard only in the morning. Every morning after a night shift (about 8 AM Chicago time), post a **morning summary** for Kaishi: tasks finished (with pull request links), pull requests merged, tasks blocked and why, tasks added or split, the `[needs-you]` items, and the open-task count.

**No questions at night** (Kaishi's rule, 2026-12-06): once Kaishi has gone to bed, do not ask Kaishi anything (no questions, no decision cards) until the morning. Decide alone, and always take the safest option: the one that can be undone, changes nothing outside the repository, and leaves `main` working. When in doubt, don't do it: hold the step (for example, keep pull requests open instead of merging when CI can't run), mark a task `blocked` with the reason, and move on to other tasks. List every such decision, with what was held and why, in the morning summary so Kaishi can change it.

## Conventions

- AVL geometry axes: x points aft, y points right, z points up. Stability-axis and body-axis outputs follow AVL exactly.
- Numbers must match the AVL reference outputs (forces to about 1e-6 relative; geometry to about 1e-10).
- Keep the real airfoil thickness in geometry types (needed later for STL export to OpenFOAM).
