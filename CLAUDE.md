# RAVL: rules for Claude and other agents

RAVL is a GPL-3.0 Rust port of MIT's AVL 3.52 (Drela and Youngren). Read `TASKS.md` before starting any work.

## Strict rules (never skip)

1. **One task at a time.** Pick an `[auto]` task in `TASKS.md` whose status is `todo` and whose dependencies are `done`. You don't have to take the lowest number: choose a sensible order (for example, finish a chain of related tasks, or do what unblocks the most work). Never pick a `[needs-you]` task. Those wait for Kaishi.
2. **Small changes only.** One task = one branch = one commit (or a few small ones). Do not refactor code outside the task's scope.
3. **Test after every task.** Before marking a task `done`, run all of these and make sure they pass:
   ```
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Also run the task's own acceptance check (listed in `TASKS.md`). Before the Cargo workspace exists (tasks T002–T003), check that the files are valid and that no existing check breaks.
4. **Never weaken a test to make it pass.** No deleting, skipping, `#[ignore]`-ing, or loosening tolerances without Kaishi's approval. If a test fails and you can't fix it within the task, revert your change, mark the task `blocked` with the reason, and move on.
5. **Record the result.** Update the task's status in `TASKS.md` (`done`, with the date and commit, or `blocked`, with the reason) in the same commit.
6. **Porting map.** When porting Fortran, add a row to `docs/porting-map.md` linking the Rust item to the Fortran file and subroutine. Keep a short `// Ported from AVL 3.52 aic.f: VVOR` comment on ported functions.
7. **Do not change** `reference/` (the pinned AVL source and its reference outputs), the license, or CI rules except in a task that says so.
8. **No coding outside the task list** unless Kaishi asks for it.

## Keeping the task list full

- `TASKS.md` must always hold **at least 50 open tasks** (status `todo`, `doing` or `blocked`).
- New tasks are added only after Kaishi has checked the finished ones: once Kaishi approves (merges) completed task PRs, add new tasks, continuing the numbering and following the roadmap phases, until there are 50 open tasks again. Do this in its own small PR.
- New tasks follow the same format: small, tagged `[auto]` or `[needs-you]`, with dependencies and a check.

## Overnight runs

When asked to "work overnight", repeat: pick the task → branch `task/Txxx-short-name` → implement → run the checks → update `TASKS.md` → commit → push → open a PR. Never merge your own PRs: Kaishi reviews them. Stop after 25 tasks or at the first `blocked` task that blocks everything else. Then post a summary listing what got done, what's blocked, and the `[needs-you]` items.

## Conventions

- AVL geometry axes: x points aft, y points right, z points up. Stability-axis and body-axis outputs follow AVL exactly.
- Numbers must match the AVL reference outputs (forces to about 1e-6 relative; geometry to about 1e-10).
- Keep the real airfoil thickness in geometry types (needed later for STL export to OpenFOAM).
