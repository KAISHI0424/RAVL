# RAVL task list

How to use this list:
- **Tags:** `[auto]` = Claude can do it alone, including overnight. `[needs-you]` = Kaishi must do or decide it.
- **Status:** `todo`, `doing`, `done (date, commit)`, or `blocked (reason)`.
- **Deps:** tasks that must be `done` first.
- **Check:** how to prove the task is good. The standard checks in `CLAUDE.md` (fmt, clippy, test) always run too.
- Rules for working on tasks are in `CLAUDE.md`. Roadmap: Phases 0–9 in the RAVL roadmap doc.

## Phase 0: Setup and reference data

| ID | Tag | Task | Deps | Check | Status |
|---|---|---|---|---|---|
| T001 | [needs-you] | Install Rust on your Windows PC (`rustup`, Visual Studio C++ Build Tools) and VS Code with rust-analyzer | – | `cargo --version` works in PowerShell | todo |
| T002 | [auto] | Add a Rust `.gitignore` and the GPL-3.0 `LICENSE` file; mention the license in the README | – | Files present; `git status` clean after a build | done (2026-12-06, `task/T002-license`) |
| T003 | [auto] | Create the Cargo workspace with empty library crates `ravl-io`, `ravl-geom`, `ravl-aero`, `ravl-dyn` and binary crates `ravl-cli`, `ravl-app`, each with one trivial test | T002 | `cargo test --workspace` passes | done (2026-12-06, `task/T003-workspace`) |
| T004 | [auto] | Add `rust-toolchain.toml` (stable), `rustfmt.toml` and workspace clippy lint settings | T003 | Standard checks pass | done (2026-12-06, `task/T004-tooling`) |
| T005 | [auto] | GitHub Actions CI: fmt, clippy `-D warnings` and tests on Ubuntu, Windows and macOS | T004 | CI green on the PR | done (2026-12-06, `task/T005-ci`; CI green on the PR) |
| T006 | [needs-you] | Turn on branch protection for `main` so it requires CI to pass (GitHub repo Settings → Branches) | T005 | Setting enabled | todo |
| T007 | [auto] | Copy the AVL 3.52 source into `reference/avl-3.52/` (drop macOS `._*` and `.DS_Store` files), with a README stating its origin and GPL license | T002 | File list matches upstream | done (2026-12-06, `task/T007-reference-src`; file list matches mirror minus 454 macOS metadata files) |
| T008 | [auto] | Script `tools/build_avl.sh` that builds the reference AVL with gfortran on Linux (installing gfortran and libX11-dev if missing) | T007 | `reference` binary runs `vanilla.avl` and quits cleanly | done (2026-12-06, `task/T008-build-avl`; vanilla.avl loads and quits with exit code 0) |
| T009 | [auto] | Script `tools/run_avl_ref.sh <case>` that drives AVL with a keystroke file and saves forces (FT), stability derivatives (ST) and eigenvalues in MRF format | T008 | Outputs for `vanilla` produced | done (2026-12-06, `task/T009-run-avl-ref`; vanilla: 5 run cases FT+ST; plane: FT, ST and eigenvalues) |
| T010 | [auto] | Generate reference outputs for every sample in `reference/avl-3.52/runs/` into `reference/outputs/`; list samples AVL itself fails on | T009 | One output folder per sample; failures listed in a README | done (2026-12-06, `task/T010-ref-outputs`; 54 of 55 samples fully OK; allegro eigenmode crash listed in reference/outputs/README.md) |
| T011 | [auto] | CI job that rebuilds AVL and checks that the reference outputs are reproducible | T005, T010 | CI job green | done (2026-12-06, `task/T011-ref-ci`; job green on the PR) |
| T012 | [auto] | Create `docs/porting-map.md`: every Fortran file and subroutine, with columns for Rust item, status and notes | T007 | Every subroutine listed | done (2026-12-06, `task/T012-porting-map`; `tools/porting_map.py check` passes) |
| T013 | [auto] | Test helper module that finds sample files and parses reference MRF outputs into structs | T003, T010 | Unit test loads `vanilla` reference | done (2026-12-06, `task/T013-testdata`) |

## Phase 1: Reading input files

| ID | Tag | Task | Deps | Check | Status |
|---|---|---|---|---|---|
| T014 | [auto] | Line tokenizer: `!`/`#` comments, blank lines, 4-letter keyword matching, number parsing with line/column errors | T003 | Unit tests for each rule | done (2026-12-06, `task/T014-tokenizer`) |
| T015 | [auto] | Data model for the `.avl` header (title, Mach, symmetry flags, Sref/Cref/Bref, Xref/Yref/Zref, optional CDp) | T014 | Unit tests | done (2026-12-06, `task/T015-header-model`) |
| T016 | [auto] | Parse the `.avl` header | T015 | Parses the header of `vanilla.avl` and `b737.avl` | done (2026-12-06, `task/T016-parse-header`) |
| T017 | [auto] | Data model + parser for `SURFACE` and its keywords (Nchord, Cspace, Nspan, Sspace, COMPONENT, YDUPLICATE, SCALE, TRANSLATE, ANGLE, NOWAKE, NOALBE, NOLOAD) | T016 | Unit tests per keyword | done (2026-12-06, `task/T017-surface`) |
| T018 | [auto] | Parse `SECTION` lines (Xle, Yle, Zle, Chord, Ainc, optional Nspan, Sspace) | T017 | Unit tests | done (2026-12-06, `task/T018-section`) |
| T019 | [auto] | Parse airfoil keywords: `NACA`, inline `AIRFOIL`, `AFILE` (with optional X1 X2 range) | T018 | Unit tests | done (2026-12-06, `task/T019-airfoil`) |
| T020 | [auto] | Parse `CLAF` and `CDCL` | T018 | Unit tests | done (2026-12-06, `task/T020-claf-cdcl`) |
| T021 | [auto] | Parse `CONTROL` and `DESIGN` | T018 | Unit tests incl. duplicate sign | done (2026-12-06, `task/T021-control-design`) |
| T022 | [auto] | Parse `BODY` blocks with `BFILE`, `SCALE`, `TRANSLATE`, `YDUPLICATE` | T017 | Unit tests | done (2026-12-06, `task/T022-body`) |
| T023 | [auto] | Integration test: every sample `.avl` parses (known-bad samples listed explicitly) | T019–T022 | Test passes | done (2026-12-06, `task/T023-all-samples`; no known-bad samples) |
| T024 | [auto] | Airfoil `.dat` reader (Selig format; detect Lednicer format) | T014 | Reads `sd7037.dat`, `ag35.dat`, all samples | done (2026-12-06, `task/T024-airfoil-reader`) |
| T025 | [auto] | Body shape file reader | T014 | Reads `fuseBD.dat`, `fuseSupra.dat` | done (2026-12-06, `task/T025-body-file`) |
| T026 | [auto] | `.mass` parser (units, g, rho, mass table, `*` scale and `+` offset lines) | T014 | Parses `plane.mass`, `b737.mass` | done (2026-12-06, `task/T026-mass`; all 10 sample .mass files parse with no skipped lines) |
| T027 | [auto] | Mass properties: total mass, CG and inertia about the CG, with units | T026 | Matches AVL's MSHO output for `plane.mass` | done (2026-12-06, `task/T027-mass-properties`; mass summary matches AVL's printout character for character for all 10 sample mass files) |
| T028 | [auto] | `.run` parser (cases, constraints, parameters) | T014 | Parses `vanilla.run`, `b737.run` | todo |
| T029 | [auto] | `.avl` writer and round-trip test (parse → write → parse gives the same model) | T023 | Round-trip passes for all samples | todo |
| T030 | [auto] | Friendly error messages (with `miette`) pointing to the file, line and column, plus snapshot tests (`insta`) | T023 | Snapshots for 5 broken inputs | todo |

## Phase 2: Geometry and mesh

| ID | Tag | Task | Deps | Check | Status |
|---|---|---|---|---|---|
| T031 | [auto] | Choose the vector type (`glam::DVec3` or `nalgebra`), add axis-convention docs and helpers | T003 | Unit tests | todo |
| T032 | [auto] | Port spacing functions (`sgutil.f`: equal, cosine, sine, −sine) | T031 | Match values printed by the Fortran | todo |
| T033 | [auto] | Port spline routines (`spline.f`: SPLINE, SEVAL, DEVAL) | T003 | Tests vs Fortran values | todo |
| T034 | [auto] | NACA 4-digit camber and thickness generator | T031 | Tests vs known NACA values | todo |
| T035 | [auto] | Camber-line extraction from airfoil coordinates (`airutil.f`) | T024, T033 | Matches AVL for `sd7037.dat` | todo |
| T036 | [auto] | Section geometry type that keeps the full airfoil shape with thickness, not just the camber line (needed for STL later) | T035 | Unit tests | todo |
| T037 | [auto] | Apply SCALE, TRANSLATE and ANGLE to surfaces and bodies | T031, T023 | Unit tests | todo |
| T038 | [auto] | Spanwise strip generation between sections (`amake.f` MAKESURF, part 1) | T032, T037 | Strip count and positions match AVL for `vanilla` | todo |
| T039 | [auto] | Chordwise vortex and control-point placement (MAKESURF, part 2) | T038 | Matches AVL element output for `vanilla` | todo |
| T040 | [auto] | Y-duplicate mirroring with control sign handling (SDUPL) | T039 | Matches AVL for a mirrored sample | todo |
| T041 | [auto] | Normal vectors with camber slope and incidence (ENCALC) | T039 | Matches AVL to 1e-10 | todo |
| T042 | [auto] | Control-surface hinge vectors and normal derivatives | T041, T021 | Matches AVL for `b737` | todo |
| T043 | [auto] | Body line discretization and mirroring (MAKEBODY, BDUPL) | T025, T037 | Matches AVL for `bd.avl` | todo |
| T044 | [auto] | Geometry comparison test across all samples | T040–T043 | All samples match to 1e-10 | todo |

## Phase 3 start: Aerodynamic kernels

| ID | Tag | Task | Deps | Check | Status |
|---|---|---|---|---|---|
| T045 | [auto] | Biot-Savart segment velocity with vortex core and Prandtl-Glauert scaling (`aic.f` VORVELC) | T031 | Analytic limits (infinite line, symmetry) + Fortran values | todo |
| T046 | [auto] | Single horseshoe influence (VVOR) | T045 | Tests vs Fortran values | todo |
| T047 | [auto] | Benchmark harness (`criterion`) for the kernels | T046 | `cargo bench` runs | todo |

## Things only Kaishi can provide

| ID | Tag | Task | Deps | Check | Status |
|---|---|---|---|---|---|
| T048 | [needs-you] | Decide the overnight policy: may Claude merge green PRs to `main` itself, or should it leave PRs for your review? And the maximum number of tasks per night (default 10) | – | Answer recorded in `CLAUDE.md` | done (2026-12-06: up to 25 tasks a night; PRs wait for Kaishi's review, no self-merge) |
| T049 | [needs-you] | Share the `.avl`, `.mass` and `.run` files of the airplanes you actually work on, so they become test cases | – | Files added under `tests/data/user/` | todo |
| T050 | [needs-you] | Before Phase 7 (GUI): send screenshots or names of apps whose look and feel you like | – | Notes added to the roadmap | todo |
