# The Mac jobs GitHub drops

A pull request starts up to seven jobs on GitHub's Mac machines. Since
December 21, GitHub cancels many of them before they start, with the message
"The job was not acquired by Runner of type hosted even after multiple
attempts". Such a job says nothing about the code, but its pull request is
not green, and VOLAR merges only green ones. This page counts the drops and
lists what could be done. Kaishi picked the first option on December 23: retry
dropped jobs until they run (see `CLAUDE.md`).

## The counts

Every Mac job created from 2026-12-10 to 2026-12-23 13:39 UTC, retries
included. "Ran" is a job that ended in success or failure on a machine.
Jobs that a newer push or a person cancelled are left out.

| Job | Workflow | Runs on pull requests that change | Ran | Dropped | Share dropped |
|-----|----------|-----------------------------------|-----|---------|---------------|
| clippy + test (macos-latest) | `ci.yml` | anything | 99 | 16 | 14% |
| wheel (macos-latest) | `python.yml` | anything | 41 | 18 | 31% |
| extension (darwin-arm64) | `vscode.yml` | the extension, the crates it needs, the samples | 94 | 20 | 18% |
| extension (darwin-x64) | `vscode.yml` | the same | 100 | 15 | 13% |
| release wheel (macos-latest) | `release-py.yml` | `release-py.yml`, `pyproject.toml` | 6 | 8 | 57% |
| build (aarch64-apple-darwin) | `release.yml` | `release.yml` | 5 | 7 | 58% |
| build (x86_64-apple-darwin) | `release.yml` | `release.yml` | 6 | 6 | 50% |

By the day a job was created:

| Day | Ran | Dropped |
|-----|-----|---------|
| December 11 to 20 | 197 | 5 |
| December 21 | 74 | 11 |
| December 22 | 37 | 24 |
| December 23, to 13:39 UTC | 43 | 50 |

So the drops are recent, and they got more frequent each day. The packaging
jobs are short (1 to 9 minutes in the middle case), the test job takes about
132 minutes.

## What could be done

| Option | What it gives | What it costs |
|--------|---------------|---------------|
| Leave the rules, retry dropped jobs | Every pull request is checked on Mac in full | A dropped job can be dropped again; pull requests wait for hours |
| Mac packaging on `main` only (`wheel`, both `extension` jobs) | Up to three fewer Mac jobs a pull request; the Mac tests stay | A packaging fault that only a Mac shows is found after the merge |
| Mac packaging only with a label on the pull request | The same, and a pull request that changes packaging can still ask for it | Someone has to remember the label |
| A dropped packaging job doesn't hold a merge, if the Mac tests passed | No change to the workflows; the tests still decide | The same fault as above can slip through, but only when a drop happens |

The Mac test job is in none of these: it is the job that finds Mac faults in
the numbers, so it should always have to pass.

GitHub re-runs a job only once every job of its run has ended. The coverage
report, which is no gate, takes about two hours, so since December 24 it is a
workflow of its own (`coverage.yml`) and a dropped Mac test no longer waits
for it.

## How it was counted

For each of the five workflows, the runs and then their jobs, with every
attempt:

```text
GET /repos/KAISHI0424/VOLAR/actions/workflows/WORKFLOW/runs?per_page=100&page=N&created=>=2026-12-10
GET /repos/KAISHI0424/VOLAR/actions/runs/RUN/jobs?filter=all&per_page=100
```

keeping the jobs whose name holds `macos` or `darwin`. A cancelled job
without a machine (`runner_name` empty) was dropped if its annotations hold
"not acquired":

```text
GET /repos/KAISHI0424/VOLAR/check-runs/JOB/annotations
```
