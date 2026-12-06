# RAVL task list

How to use this list:
- **Tags:** `[auto]` = Claude can do it alone, including overnight. `[needs-you]` = Kaishi must do or decide it.
- **Size:** `S` = one routine or feature with its tests (an hour or two), `M` = about half a day, `L` = more than that. Split `L` tasks into smaller ones before starting them.
- **Status:** `todo`, `doing`, `done (date, branch)`, `blocked (reason)`, or `split (into ...)`.
- **Deps:** tasks that must be `done` first.
- **Check:** how to prove the task is good. The strict testing rules in `CLAUDE.md` always apply too.
- Rules for working on tasks are in `CLAUDE.md`. Roadmap: Phases 0–9 in the RAVL roadmap doc.

## Next up

The planned order of the next tasks: easiest first, preferring tasks that unblock others. Update it whenever tasks finish or new ones arrive.

1. T073 SRDVELC port (M; probe data from T139 ready), then the VSRD port (data from T144)
2. T180, T181 `.run` reader (S; T181 also needs T057), then T182
3. T183, T184, T185 geometry reference dump (S): unblocks Phase 2 through T066
4. T111 CLI skeleton (S), then T113 `ravl mass` and T132 completions
5. T126 STL writer (S), then T129 watertight checker; T158 and T164 NACA shapes for STL (S)
6. T070 geometry JSON export, T037 SCALE/TRANSLATE/ANGLE (S), T159 condition-estimate benchmark (S)
7. T035 GETCAM camber line (M), T057 run-case tables (M), T029 `.avl` writer (M), T030 error messages (M)
8. CI tasks T054, T128, T053, T117 once CI runs again

**Waiting for CI (2026-12-06):** GitHub Actions stopped starting jobs (minutes or spending limit). The CI tasks T054, T128 and T053 wait until CI runs again; pull requests stay open, stacked, until then unless Kaishi decides otherwise.

**Parked until Kaishi says go (2026-12-06):** the GUI tasks (Phase 7: T118, T119, T120, T121, T131, T135, T136, T137, T138) and the theory check (Phase 8b: T122, T123, T130, T133, T148, T149, wanted later). They stay in the list but are not picked until then.

## Phase 0: Setup and reference data

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T001 | [needs-you] | – | Install Rust on your Windows PC (`rustup`, Visual Studio C++ Build Tools) and VS Code with rust-analyzer | – | `cargo --version` works in PowerShell | done (2026-12-06: Kaishi installed Rust 1.100.1; `cargo test --workspace` passes on the Windows PC in `C:\dev\RAVL`) |
| T002 | [auto] | – | Add a Rust `.gitignore` and the GPL-3.0 `LICENSE` file; mention the license in the README | – | Files present; `git status` clean after a build | done (2026-12-06, `task/T002-license`) |
| T003 | [auto] | – | Create the Cargo workspace with empty library crates `ravl-io`, `ravl-geom`, `ravl-aero`, `ravl-dyn` and binary crates `ravl-cli`, `ravl-app`, each with one trivial test | T002 | `cargo test --workspace` passes | done (2026-12-06, `task/T003-workspace`) |
| T004 | [auto] | – | Add `rust-toolchain.toml` (stable), `rustfmt.toml` and workspace clippy lint settings | T003 | Standard checks pass | done (2026-12-06, `task/T004-tooling`) |
| T005 | [auto] | – | GitHub Actions CI: fmt, clippy `-D warnings` and tests on Ubuntu, Windows and macOS | T004 | CI green on the PR | done (2026-12-06, `task/T005-ci`; CI green on the PR) |
| T006 | [needs-you] | – | Turn on branch protection for `main` so it requires CI to pass (GitHub repo Settings → Branches) | T005 | Setting enabled | done (2026-12-06: Claude added required checks `rustfmt` and `clippy + test` on all three systems to the "Protect main" ruleset at Kaishi's request; GitHub enforces it only once the repo is public or on a paid plan) |
| T007 | [auto] | – | Copy the AVL 3.52 source into `reference/avl-3.52/` (drop macOS `._*` and `.DS_Store` files), with a README stating its origin and GPL license | T002 | File list matches upstream | done (2026-12-06, `task/T007-reference-src`; file list matches mirror minus 454 macOS metadata files) |
| T008 | [auto] | – | Script `tools/build_avl.sh` that builds the reference AVL with gfortran on Linux (installing gfortran and libX11-dev if missing) | T007 | `reference` binary runs `vanilla.avl` and quits cleanly | done (2026-12-06, `task/T008-build-avl`; vanilla.avl loads and quits with exit code 0) |
| T009 | [auto] | – | Script `tools/run_avl_ref.sh <case>` that drives AVL with a keystroke file and saves forces (FT), stability derivatives (ST) and eigenvalues in MRF format | T008 | Outputs for `vanilla` produced | done (2026-12-06, `task/T009-run-avl-ref`; vanilla: 5 run cases FT+ST; plane: FT, ST and eigenvalues) |
| T010 | [auto] | – | Generate reference outputs for every sample in `reference/avl-3.52/runs/` into `reference/outputs/`; list samples AVL itself fails on | T009 | One output folder per sample; failures listed in a README | done (2026-12-06, `task/T010-ref-outputs`; 54 of 55 samples fully OK; allegro eigenmode crash listed in reference/outputs/README.md) |
| T011 | [auto] | – | CI job that rebuilds AVL and checks that the reference outputs are reproducible | T005, T010 | CI job green | done (2026-12-06, `task/T011-ref-ci`; job green on the PR) |
| T012 | [auto] | – | Create `docs/porting-map.md`: every Fortran file and subroutine, with columns for Rust item, status and notes | T007 | Every subroutine listed | done (2026-12-06, `task/T012-porting-map`; `tools/porting_map.py check` passes) |
| T013 | [auto] | – | Test helper module that finds sample files and parses reference MRF outputs into structs | T003, T010 | Unit test loads `vanilla` reference | done (2026-12-06, `task/T013-testdata`) |
| T051 | [auto] | S | Fortran probe harness: `tools/probes/` builds small Fortran driver programs against the pinned AVL sources (double precision) and writes their results to `tests/data/probes/<name>.txt` with 17 significant digits. First probe: SPACER | T008 | Probe output regenerates byte for byte; the reference CI job also checks the probe outputs | done (2026-12-06, `task/T051-probes`; SPACER probe, 126 calls; output reproduced byte for byte) |
| T052 | [auto] | S | Add `proptest` and property tests for the lexer and `fortran_g` (numbers printed by Rust parse back exactly; `G12.4` text re-parses to 4 significant digits) | T014, T027 | Property tests pass with 1,000 cases each | done (2026-12-06, `task/T052-proptest`; `crates/ravl-io/tests/properties.rs`; 9 properties, 1,000 cases each) |
| T053 | [auto] | S | Code-coverage report in CI (`cargo llvm-cov` on Ubuntu, uploaded as an artifact; no gate yet) | T005 | Report produced on the PR | todo |
| T054 | [auto] | S | Build the docs in CI with warnings as errors (`RUSTDOCFLAGS=-D warnings cargo doc --workspace --no-deps`) | T005 | CI job green | todo |
| T141 | [auto] | S | Porting-map consistency test: every `// Ported from AVL 3.52 <file>: <NAME>` comment in the Rust code has a `ported` row in `docs/porting-map.md` naming that Rust item, and every `ported` row points to an item that exists | T012 | Test passes; fails with the exact routine name when a comment or row is removed | done (2026-12-06, `task/T141-porting-map-test`; tests/porting_map.rs: 51 comments and 268 rows agree (row names the item, ported items exist with their comment); fixed SDUPL, TRISOL, VVOR, INPUT, MASGET rows and the READBL record reader's comment) |
| T142 | [auto] | S | Probe inventory test: every probe in `tools/probes/src/` has a committed output in `tests/data/probes/` and every output has a probe | T051 | Test passes; fails naming the file for a missing or extra output | done (2026-12-06, `task/T142-probe-inventory`; probe_inventory.rs: probes, outputs, inputs, generators and Rust readers all match up; each gap reported naming the file) |
| T153 | [auto] | S | Reference CI regenerates every probe input in `tools/probes/data/` from its script and fails on a difference (this task may change the reference CI workflow) | T134 | CI job green; a hand-edited input line makes it fail naming the file | done (2026-12-06, `task/T153-probe-inputs-ci`; tools/probes/gen_inputs.sh; reference CI regenerates tools/probes/data and diffs it) |
| T145 | [auto] | S | README status table (tasks done/open per roadmap phase) generated from `TASKS.md` by a small tool, with a test that fails when the README table is out of date | T003 | Test passes on the committed README; changing a task status without regenerating makes it fail with the phase named | done (2026-12-06, `task/T145-readme-status`; README status table from TASKS.md via the readme-status tool; staleness test) |
| T128 | [auto] | S | Dependency licence and advisory check in CI with `cargo deny` (every dependency licence compatible with GPL-3.0, no known security advisories) | T005 | CI job green; `cargo deny check licenses` fails on a scratch crate that adds a GPL-incompatible dependency | todo |

## Phase 1: Reading input files

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T014 | [auto] | – | Line tokenizer: `!`/`#` comments, blank lines, 4-letter keyword matching, number parsing with line/column errors | T003 | Unit tests for each rule | done (2026-12-06, `task/T014-tokenizer`) |
| T015 | [auto] | – | Data model for the `.avl` header (title, Mach, symmetry flags, Sref/Cref/Bref, Xref/Yref/Zref, optional CDp) | T014 | Unit tests | done (2026-12-06, `task/T015-header-model`) |
| T016 | [auto] | – | Parse the `.avl` header | T015 | Parses the header of `vanilla.avl` and `b737.avl` | done (2026-12-06, `task/T016-parse-header`) |
| T017 | [auto] | – | Data model + parser for `SURFACE` and its keywords (Nchord, Cspace, Nspan, Sspace, COMPONENT, YDUPLICATE, SCALE, TRANSLATE, ANGLE, NOWAKE, NOALBE, NOLOAD) | T016 | Unit tests per keyword | done (2026-12-06, `task/T017-surface`) |
| T018 | [auto] | – | Parse `SECTION` lines (Xle, Yle, Zle, Chord, Ainc, optional Nspan, Sspace) | T017 | Unit tests | done (2026-12-06, `task/T018-section`) |
| T019 | [auto] | – | Parse airfoil keywords: `NACA`, inline `AIRFOIL`, `AFILE` (with optional X1 X2 range) | T018 | Unit tests | done (2026-12-06, `task/T019-airfoil`) |
| T020 | [auto] | – | Parse `CLAF` and `CDCL` | T018 | Unit tests | done (2026-12-06, `task/T020-claf-cdcl`) |
| T021 | [auto] | – | Parse `CONTROL` and `DESIGN` | T018 | Unit tests incl. duplicate sign | done (2026-12-06, `task/T021-control-design`) |
| T022 | [auto] | – | Parse `BODY` blocks with `BFILE`, `SCALE`, `TRANSLATE`, `YDUPLICATE` | T017 | Unit tests | done (2026-12-06, `task/T022-body`) |
| T023 | [auto] | – | Integration test: every sample `.avl` parses (known-bad samples listed explicitly) | T019–T022 | Test passes | done (2026-12-06, `task/T023-all-samples`; no known-bad samples) |
| T024 | [auto] | – | Airfoil `.dat` reader (Selig format; detect Lednicer format) | T014 | Reads `sd7037.dat`, `ag35.dat`, all samples | done (2026-12-06, `task/T024-airfoil-reader`) |
| T025 | [auto] | – | Body shape file reader | T014 | Reads `fuseBD.dat`, `fuseSupra.dat` | done (2026-12-06, `task/T025-body-file`) |
| T026 | [auto] | – | `.mass` parser (units, g, rho, mass table, `*` scale and `+` offset lines) | T014 | Parses `plane.mass`, `b737.mass` | done (2026-12-06, `task/T026-mass`; all 10 sample .mass files parse with no skipped lines) |
| T027 | [auto] | – | Mass properties: total mass, CG and inertia about the CG, with units | T026 | Matches AVL's MSHO output for `plane.mass` | done (2026-12-06, `task/T027-mass-properties`; mass summary matches AVL's printout character for character for all 10 sample mass files) |
| T028 | [auto] | M | `.run` parser (cases, constraints, parameters) | T014 | Parses `vanilla.run`, `b737.run` | split (into T180–T182) |
| T029 | [auto] | M | `.avl` writer and round-trip test (parse → write → parse gives the same model) | T023 | Round-trip passes for all samples | todo |
| T030 | [auto] | M | Friendly error messages (with `miette`) pointing to the file, line and column, plus snapshot tests (`insta`) | T023 | Snapshots for 5 broken inputs | todo |
| T055 | [auto] | S | One shared `Warning` type at the `ravl_io` crate root, used by the `.avl` and `.mass` readers (still re-exported from `avl`) | T026 | Unit tests; no public API removed | done (2026-12-06, `task/T055-warning`; `ravl_io::Warning`, re-exported as `ravl_io::avl::Warning`) |
| T056 | [auto] | S | `.mass` writer and round trip (parse → write → parse gives the same units, g, rho and rows) | T026 | Round trip passes for all 10 sample `.mass` files | done (2026-12-06, `task/T056-mass-writer`; `MassFile::write`, `write_mass_file`; all 10 samples and 1,000 random files round trip) |
| T057 | [auto] | M | Run-case parameter and variable tables from `avl.f` (PARSET, PARNSET, VARINI, RUNINI): names, unit names and defaults as Rust enums | T027 | Names, units and defaults match `avl.f` for every parameter; unit tests | todo |
| T058 | [auto] | S | Apply mass properties to run cases like AVL's MASPUT (mass, inertia, CG, g, rho) | T057 | Matches the values AVL writes to `plane.run` and `b737.run` | todo |
| T059 | [auto] | S | `.run` writer (RUNSAV) and round trip | T182 | Round trip passes for every sample `.run` file | todo |
| T060 | [auto] | S | Case loader `ravl_io::case::load(path)`: reads the `.avl`, then `<name>.mass` and `<name>.run` beside it as AVL does, and finds AFILE/BFILE files relative to the `.avl` folder | T024, T025, T026, T182 | Unit tests with temporary folders | todo |
| T061 | [auto] | S | Sample-wide load test: every sample loads with all its airfoil and body files (only `suprabad`, whose body file is missing for AVL too, may fail) | T060 | Test passes | todo |
| T134 | [auto] | S | Match AVL's `GETFLT` field counting exactly (found by T052): a tab does not separate fields (AVL reads only `1` from `1<TAB>2`), a comma after a blank or another comma counts an empty field that keeps its old value (`1,,2` is 3 fields), and `/` counts as a field and ends the read (`1 2 / 3` is 4 fields with 2 values set). Where AVL stops with a runtime error (`1 ,2`), RAVL returns an error naming the column | T014, T051 | Field count and values match a `GETFLT` probe on 300+ generated lines | done (2026-12-06, `task/T134-getflt-fields`; exact port ravl_io::userio::getflt; matches AVL on all 373 probe lines with N = 0 and 3) |
| T150 | [auto] | S | Exact list-directed `READ(LINE,*)` reader (the gfortran rules `GETFLT` uses, shared with `userio::list_read`): reads exactly n items, null values keep defaults, `/` ends the read, end of line is an error | T134 | Matches a new probe that does `READ(LINE,*)` of 1, 3 and 6 reals on all 373 GETFLT probe lines (values, ERR and END outcomes) | done (2026-12-06, `task/T150-list-read`; ravl_io::userio::read_reals; matches gfortran READ on all 373 lines with 1, 3 and 6 items) |
| T151 | [auto] | S | Read the `.avl` header numbers (Mach; IYSYM IZSYM ZSYM; Sref Cref Bref; Xref Yref Zref; optional CDp) with the T150 reader, with AVL's error for a bad line | T150, T016 | Header of every sample unchanged; exact errors for bad, short and slash-ended header lines | done (2026-12-06, `task/T151-header-read`; header read with read_items (INTEGER flags too); new read_ints probe; exact errors) |
| T152 | [auto] | S | Read the single-line keyword values that AVL reads with `READ(LINE,*)` (NOWAKE-style flags excluded: `NVB BSPACE`, `YDUPL`, `COMPONENT`, `SCALE`, `TRANSLATE`, `ANGLE`, `CLAF`, `CDCL`, `DESIGN` index) with the T150 reader | T150 | Every sample parses unchanged; exact error for each keyword with a bad value line | done (2026-12-06, `task/T152-keyword-read`; BODY, YDUPLICATE, COMPONENT, SCALE, TRANSLATE, ANGLE, CDCL, NACA, CLAF value lines via Line::read; exact errors per keyword) |
| T157 | [auto] | S | Retire the looser number readers: move the last users of `parse_numbers` / `first_numbers` (the `.mass` unit values) onto the exact `READ` port where AVL uses `READ`, then remove or make private what is unused | T152 | Every sample and mass file parses unchanged; no public loose reader left without a documented reason | done (2026-12-06, `task/T157-loose-readers`; parse_numbers, Line::numbers, Line::first_numbers removed; .mass parameter values read with the exact READ port (400-line probe); fixed ';' null rule in list_read; fortran_number kept public for coords until T165) |
| T165 | [auto] | S | Airfoil coordinate files (`AFILE`) read with the exact ports: the name line, the optional `GETFLT` range line and the `READ(LU,*) XBT, YBT` pairs (a list-directed READ that may span lines); then make `lexer::fortran_number` private | T157 | Every sample airfoil file reads unchanged; a probe of AVL's `READ(LU,*)` on 100+ generated files (pairs split over lines, nulls, `/`, bad values) matches exactly | done (2026-12-06, `task/T165-coords-exact`; READBL probe on 168 generated files; exact multi-record READ (userio::read_reals_from_records, record-end rules found by the probe); lexer::fortran_number removed) |
| T160 | [auto] | S | RDLINE probe: a Fortran driver runs AVL's `RDLINE` (comment lines, blank lines, leading blanks, tabs, `!` after the first column) over a generated file of 300+ lines, and `significant_lines` must return the same lines, numbers and text | T051 | Every line matches the probe exactly | done (2026-12-06, `task/T160-rdline-probe`; probe rdline.f (verbatim RDLINE) on 378 generated lines; significant_lines now exact: 256 columns, tab lines kept, blanks before inline ! kept; names/title trim trailing blanks) |
| T161 | [auto] | S | `parse_avl` never panics: property tests on random text and on samples with random lines deleted, duplicated or mutated | T023 | 5,000 cases without a panic; every error has a line number inside the file | done (2026-12-06, `task/T161-avl-no-panic`; property tests (3 x 5,000 cases): random text, header + random lines, edited samples; fixed: an empty file gave an error at line 0) |
| T162 | [auto] | S | The `.mass` parser never panics: the same kind of property tests as T161 | T026 | 5,000 cases without a panic; every error has a line number inside the file | done (2026-12-06, `task/T162-mass-no-panic`; property tests (2 x 5,000 cases): random text and edited samples; properties, report and writer also exercised; no bug found) |
| T166 | [auto] | S | Title and names keep AVL's lengths: the configuration title is `CHARACTER*80`, surface and body names `CHARACTER*40` (`STITLE`, `BTITLE`), control and design names as AVL declares them; longer text is cut as AVL cuts it, with a warning naming the line | T160 | Exact names for samples; exact cut and warning text for 79/80/81 and 39/40/41-character names | done (2026-12-06, `task/T166-name-lengths`; title 80, surface/body names 40, control/design names 16 characters, with a warning when text is cut; follow-up quirks in T170) |
| T167 | [auto] | S | `read_coordinates` never panics: property tests on random text and on generated airfoil files with random lines deleted, duplicated or mutated | T165 | 5,000 cases without a panic; every error has a line number inside the file | done (2026-12-06, `task/T167-coords-no-panic`; property tests (2 x 5,000 cases) on random text and edited sample .dat files; no bug found (w04/w10.dat are not coordinate files: AVL and RAVL both reject them)) |
| T168 | [auto] | S | Non-ASCII input: AVL counts bytes, RAVL counts characters. Warn once per file (with the first line number) when a `.avl`, `.mass` or coordinate file holds non-ASCII text, and document where column limits (80, 128, 256) could then differ from AVL | T160 | Exact warning text and line number; ASCII samples give no warning | done (2026-12-06, `task/T168-non-ascii`; one warning per file at the first non-ASCII line, naming the column limits of that file kind (.avl, .mass, coordinate files); CoordinateFile gains warnings) |
| T169 | [auto] | S | The five `MASGET` parameter blocks (`Lunit`, `Munit`, `Tunit`, `g`, `rho`) differ only in their names: a test compares them as text, so the `Lunit` probe (T157) covers all five | T157 | Test passes on AVL 3.52 and fails when one block is edited | done (2026-12-06, `task/T169-masget-blocks`; text check in tests/mass_units_probe.rs; four planted edits each caught) |
| T170 | [auto] | S | `CONTROL` and `DESIGN` lines exactly as AVL reads them: `GETFLT` sees only `LINE(NNAME+1:120)`, and a control name of 16 or more characters never matches an earlier one (AVL's `NDNAME = INDEX(DNAME,' ') - 1` is -1 for a full `CHARACTER*16` name), so each such line declares a new control variable; design names match on the first `NNAME` characters only | T166 | Exact numbers for a control line longer than 120 columns; exact control and design variable lists for repeated long and prefix names, checked against AVL's output for a test file | done (2026-12-06, `task/T170-control-lines`; numbers read from LINE(NNAME+1:120) only; control names of 16+ characters never match (7 controls, as AVL lists for tests/data/avl-quirks/controls.avl)) |
| T171 | [auto] | S | Control and design variable counts for every sample: `control_names().len()` and `design_names().len()` equal the "N Control variables" and "N Design parameters" lines of each `reference/outputs/<case>/avl.log` | T170 | Every sample with a log matches; the test fails naming the case when a count differs | done (2026-12-06, `task/T171-variable-counts`; tests/variables.rs: counts match all 55 avl.log summaries (97 controls, 12 designs) and names match every ft-<n>.txt listing) |
| T172 | [auto] | S | `AFILE` and `BFILE` file names exactly as AVL takes them (`ainput.f` lines 805–860 and 940–960: the text after the keyword or the next line, double quotes, `STRIP`, the 256-character `CNAME`), with unit tests for every branch | T160 | Exact names for quoted, unquoted, blank-containing, unclosed-quote and next-line forms, matching a reading of the Fortran line by line | done (2026-12-06, `task/T172-file-names`; avl::file_name exact (STRIP keeps tabs, empty names, first quote pair); probe file_name runs AVL's AFILE and BFILE blocks on 366 lines; proptests) |
| T173 | [auto] | S | `AIRFOIL` inline coordinates exactly as AVL reads them (`ainput.f` from line 723): which lines it takes as coordinates and where it stops, checked by a probe that copies the block verbatim | T160, T051 | Probe on 100+ generated `AIRFOIL` blocks; points and the next keyword line match exactly | done (2026-12-06, `task/T173-airfoil-probe`; avl::airfoil_points: nulls keep the block's earlier value, 300+ points warn (AVL stops), AVL runtime errors are errors; probe airfoil runs AVL's loop on 207 blocks) |
| T174 | [auto] | S | Windows line ends (CRLF) in `.avl`, `.mass` and coordinate files: a probe shows what the gfortran-built AVL reads from CRLF lines (the `\r` stays in `LINE`); RAVL keeps treating CRLF as a line end and warns once per file where AVL would read the line differently | T160, T051 | Probe on CRLF copies of the RDLINE and file-name inputs; RAVL's lines equal AVL's with the `\r` removed, and the warning appears exactly for the files where they differ | done (2026-12-06, `task/T174-line-ends`; probe records: gfortran ends a record at LF, CR LF and also a lone CR (the task guessed the CR stays in LINE; it does not). lexer::records now splits .avl, .mass and coordinate files the same way, so RAVL reads them like AVL and no warning is needed) |
| T175 | [auto] | S | Surface `LRANGE` flag exactly as AVL sets it (`ainput.f` lines 321, 669, 753, 835, 937): false once any `NACA`, `AIRFOIL` or `AFILE` line of the surface has a partial x/c range, also when the `AFILE` name then has bad quotes, and when a `BFILE` with a partial range follows (AVL sets the flag of the last surface read) | T172 | A unit test for each of the five lines plus a `.avl` file mixing them, with the flag AVL would set for every surface | done (2026-12-06, `task/T175-lrange`; Surface::full_range (LRANGE) cleared at the keyword line like AVL; 20 scenario files checked against AVL's own CPOM verdict; BFILE's LRANGE(0) write documented) |
| T176 | [auto] | S | `NACA` designator read exactly as AVL: `READ(LINE,*) IDES` reads the whole 256-character `LINE`, including text after an inline `!` (`2412!x` is a read error in AVL), with gfortran's integer rules (`2412.0`, `+2412`, `24,12`, overflow) | T160, T051 | Probe on 200+ generated designator lines; RAVL's number or error matches AVL's on every line | done (2026-12-06, `task/T176-naca-designator`; Line::full: every READ(LINE,*) line (NACA designator, header, YDUP, SCALE, CDCL, CLAF, ...) now sees the inline comment like AVL; probe naca_line on 260 lines) |
| T177 | [auto] | S | Misplaced-line warnings exactly as AVL: every `** Misplaced line` branch of `ainput.f` (airfoil keywords with no section, `BFILE`/`BSEC` with no body, `CDCL`, `CLAF`, `CONTROL`, `DESIGN`, flags with no surface, ...) on scenario files run through the reference AVL | T160 | For each scenario file, RAVL warns on exactly the lines AVL's log names, and the rest of the file reads the same (surface and body lists as in AVL's log) | done (2026-12-06, `task/T177-misplaced-lines`; misplaced reasons now AVL's exact text; 3 scenario files reach all 16 reasons (41 misplaced lines) and match AVL's log line for line, with the ignored data lines and built surfaces/bodies) |
| T178 | [auto] | S | Read errors exactly as AVL: a bad value on any `READ(LINE,*)` keyword line makes AVL print `** Read error on line N` and stop loading; scenario files (one per keyword) run through the reference AVL | T176 | For each scenario, RAVL's error names the same line number as AVL's log; files AVL loads, RAVL loads | done (2026-12-06, `task/T178-read-errors`; 33 scenario files (one spoilt line each, every READ/GETFLT keyword line) run through AVL: RAVL errors on the same line for all 28 read errors, 3 runtime errors and 1 STOP, and loads the base file AVL loads; no parser change was needed) |
| T179 | [auto] | S | End of file right after a keyword (`NACA`, `AIRFOIL`, `AFILE`, `BFILE`, `SURFACE`, `BODY`, `SECTION`, `CONTROL`, ...): what AVL does there (its `RDLINE` returns `EOF` with a stale `NLINE`), checked with scenario files run through the reference AVL; RAVL's behaviour per keyword documented and tested | T172 | One scenario per keyword with AVL's log committed; RAVL's result (error or the same model as AVL) asserted for each | done (2026-12-06, `task/T179-eof-after-keyword`; 26 truncated files run through AVL: 21 read errors on the keyword line, AVL hangs after AFILE/BFILE/CONTROL/DESIGN and quits after AIRFOIL; RAVL errors at the last line for all. Found and fixed: AIRFOIL with fewer than 2 points (AVL hangs) is now an error) |
| T180 | [auto] | S | `.run` line classes exactly as AVL's `RUNGET` (`avl.f`): an 80-column `LINE`; a `:` starts run case `IR` read from `LINE(KCOL-3:KCOL-1)` (cases outside 1..NRMAX are skipped with AVL's message); `->` with `=` is a constraint line, `=` alone a parameter line; every other line, and every line before the first case, is ignored | T014 | Probe that copies RUNGET's classification on 200+ generated lines; class, case index and title (`RTITLE`, stripped) match on every line | todo |
| T181 | [auto] | S | `.run` names matched as `RUNGET` does: `VARN`/`CONN` (12 characters) and `PARN` (8), stripped, found by `INDEX` (first table entry that contains the text) in `VARNAM`, `CONNAM` and `PARNAM`; "Ignoring unrecognized variable/constraint/parameter" warnings | T180, T057 | Unit tests for every table entry, prefixes, ambiguous and unknown names, with AVL's exact warning text | todo |
| T182 | [auto] | S | `.run` values and errors as `RUNGET`: `READ(LINE(KEQU+1:80),*)` for constraint and parameter values, a read error ends the file with AVL's message and `NRUN = 0`, `NRUN` is the largest case index; all 16 sample `.run` files read | T181 | Every sample `.run` gives the cases, constraints and parameter values that AVL lists for it (reference outputs); read-error scenarios match AVL's line numbers | todo |

## Phase 2: Geometry and mesh

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T031 | [auto] | S | Choose the vector type (`glam::DVec3` or `nalgebra`), add axis-convention docs and helpers | T003 | Unit tests | done (2026-12-06, `task/T031-vec3`; glam DVec3; CROSS and DOT bit-identical to the Fortran on 78 probe rows) |
| T032 | [auto] | S | Port spacing functions (`sgutil.f`: equal, cosine, sine, −sine) | T031, T051 | Match values printed by the Fortran | done (2026-12-06, `task/T032-spacing`; SPACER and CSPACER match the Fortran probes (546 calls) to 1e-15) |
| T033 | [auto] | S | Port the spline-building routines AVL uses (`spline.f`: SCALC, SPLIND, SEGSPL) | T051 | Tests vs Fortran values | done (2026-12-06, `task/T033-spline-build`; SCALC, SPLIND, SEGSPL bit-identical to the Fortran on 35 probe calls) |
| T034 | [auto] | S | NACA 4-digit camber and thickness generator | T031 | Tests vs known NACA values | done (2026-12-06, `task/T034-naca`; probe naca.f copies ainput.f lines 676–720; 70 sections bit-identical, AVL camber quirk kept and documented; standard camber in T164) |
| T035 | [auto] | M | Camber-line extraction from airfoil coordinates (`airutil.f`) | T024, T064 | Matches AVL for `sd7037.dat` | todo |
| T036 | [auto] | S | Section geometry type that keeps the full airfoil shape with thickness, not just the camber line (needed for STL later) | T035 | Unit tests | todo |
| T037 | [auto] | S | Apply SCALE, TRANSLATE and ANGLE to surfaces and bodies | T031, T023 | Unit tests | todo |
| T038 | [auto] | L | Spanwise strip generation between sections (`amake.f` MAKESURF, part 1) | T032, T037, T066 | Strip count and positions match AVL for `vanilla` | todo |
| T039 | [auto] | L | Chordwise vortex and control-point placement (MAKESURF, part 2) | T038, T066 | Matches AVL element output for `vanilla` | todo |
| T040 | [auto] | M | Y-duplicate mirroring with control sign handling (SDUPL) | T039, T066 | Matches AVL for a mirrored sample | todo |
| T041 | [auto] | M | Normal vectors with camber slope and incidence (ENCALC) | T039, T066 | Matches AVL to 1e-10 | todo |
| T042 | [auto] | M | Control-surface hinge vectors and normal derivatives | T041, T021, T066 | Matches AVL for `b737` | todo |
| T043 | [auto] | M | Body line discretization and mirroring (MAKEBODY, BDUPL) | T025, T037, T066 | Matches AVL for `bd.avl` | todo |
| T044 | [auto] | S | Geometry comparison test across all samples | T040–T043, T066 | All samples match to 1e-10 | todo |
| T062 | [auto] | S | Port AKIMA and NRMLIZ (`sgutil.f`) | T051 | Probe values match to 1e-14 relative on 30+ inputs | done (2026-12-06, `task/T062-akima`; AKIMA and NRMLIZ bit-identical on 263 probe calls) |
| T063 | [auto] | S | Port the spline evaluation routines SEVAL, DEVAL, D2VAL, SINVRT (`spline.f`) | T033, T051 | Probe values match to 1e-13 relative | done (2026-12-06, `task/T063-spline-eval`; SEVAL, DEVAL, D2VAL, SINVRT bit-identical on 298 probe calls) |
| T064 | [auto] | S | Port LEFIND and NORMIT (`airutil.f`) | T063 | Probe values match for every sample airfoil file | done (2026-12-06, `task/T064-lefind-normit`; LEFIND and NORMIT bit-identical on all 24 sample airfoil files) |
| T065 | [auto] | M | Geometry reference dump: a Fortran driver loads each sample through AVL's own INPUT, MAKESURF, MAKEBODY and ENCALC and writes strip, vortex, control-point, normal and body-node arrays (17 digits) to `reference/outputs/<case>/geom.txt` | T051, T010 | Dump exists for every sample AVL can read; reference CI reproduces it | split (into T183–T185) |
| T183 | [auto] | S | Geometry dump driver, part 1: a Fortran program in `tools/` that loads a sample through AVL's own `INPUT`, `MAKESURF` and `ENCALC` and writes the strip arrays (leading edges, chords, widths, incidences, strip-to-surface map) with 17 digits | T051, T010 | Runs on `vanilla`; output identical on a rerun; strip count equals AVL's log | todo |
| T184 | [auto] | S | Geometry dump driver, part 2: add the vortex arrays (bound-leg ends, control points, normals, chordwise spacing, control gains) | T183 | Arrays present for `vanilla` and `b737`; vortex counts equal AVL's log | todo |
| T185 | [auto] | S | Geometry dump driver, part 3: body-node arrays (`MAKEBODY`), and a dump `reference/outputs/<case>/geom.txt` for every sample AVL can read, reproduced by the reference CI job | T184 | Dump exists for every sample AVL reads (failures listed in the outputs README); reference CI reproduces it | todo |
| T066 | [auto] | S | Parser for `geom.txt` in `ravl-testdata` | T185 | Unit test loads `vanilla` and `b737` | todo |
| T067 | [auto] | S | Geometry data types in `ravl-geom` (surface, strip, vortex element, body node), each field documented with the AVL array it mirrors | T031 | Unit tests | done (2026-12-06, `task/T067-geom-types`; ravl_geom::mesh: Surface, Strip, VortexElement, Body, BodyNode, Mesh::validate for AVL's array layout) |
| T068 | [auto] | S | Strip and vortex counts per sample match AVL's log ("N Strips", "N Vortices") | T039, T040 | All samples match | todo |
| T069 | [auto] | S | Interpolate a section shape between two airfoils at a span fraction, keeping thickness (for camber and later for STL) | T036 | Unit tests: end points exact, thickness linear | todo |
| T070 | [auto] | S | Export geometry to JSON (`serde`) for debugging and the GUI | T067 | Snapshot test for `vanilla` | todo |

## Phase 3: Aerodynamic solver

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T045 | [auto] | M | Biot-Savart segment velocity with vortex core and Prandtl-Glauert scaling (`aic.f` VORVELC) | T031, T072 | Analytic limits (infinite line, symmetry) + Fortran values | done (2026-12-06, `task/T045-vorvelc`; `ravl_aero::vorvelc`; bit-identical on all 111 probe rows) |
| T046 | [auto] | S | Single horseshoe influence (VVOR) | T045, T072 | Tests vs Fortran values | done (2026-12-06, `task/T046-vvor`; `ravl_aero::vvor`; bit-identical on all 33 probe lattices) |
| T140 | [auto] | S | Parallel `vvor` with `rayon` (rows of points in parallel) giving bit-identical results to the serial version | T046 | Bit-identical on every VVOR probe case and on a random 500-vortex lattice | done (2026-12-06, `task/T140-parallel-vvor`; rayon over rows; bit-identical on all 33 probe lattices and a 500-vortex lattice in 7 plane setups) |
| T143 | [auto] | S | Prandtl-Glauert factor `beta = sqrt(1 - Mach^2)` as AVL computes it (`BETM`), with an error for Mach >= 1 or negative instead of AVL's NaN | T031 | Exact for Mach 0, 0.3, 0.8, 0.999; exact error text for 1, 1.2, -0.1, NaN | done (2026-12-06, `task/T143-prandtl-glauert`; bits match gfortran for Mach 0, 0.3, 0.8, 0.999) |
| T146 | [auto] | S | Mach scaling property of `vorvelc`: the velocity at `beta` equals the `beta = 1` velocity of the geometry with x distances divided by `beta`, with u divided by `beta` (the Prandtl-Glauert stretch AVL uses) | T045, T143 | Property test over 1,000 random segments, points and Mach 0 to 0.95, to 1e-13 relative; bit-identical where `beta` is a power of two | done (2026-12-06, `task/T146-mach-scaling`; 3 property tests (1,000 cases each): 1e-13 general, bit-identical for power-of-two beta and for a point at x = 0) |
| T154 | [auto] | S | Image-plane boundary conditions in `vvor`: with `iysym = 1` the velocity normal to the plane y = ysym vanishes on it, with `izsym = 1` the same for z = zsym, and with -1 the tangential components vanish instead | T046 | Property tests (1,000 cases each) to 1e-13 of one leg's velocity scale, for points on the planes away from the legs | done (2026-12-06, `task/T154-image-planes`; property tests for wall and free-surface images in y and z, 1e-13 of one leg's velocity scale) |
| T155 | [auto] | S | Warn when the influence matrix is nearly singular: `Lu` gains a 1-norm condition estimate, and a solve with an estimate above 1e12 returns a warning (a RAVL addition; AVL solves silently) | T076 | Exact warning text; estimate within a factor 3 of the true condition number on 50 random and Hilbert matrices; well-conditioned AIC-like matrices give no warning | done (2026-12-06, `task/T155-condition`; Hager/LAPACK DLACON 1-norm estimate in Lu; warning above 1e12; within a factor 3 of the exact value on 59 matrices) |
| T159 | [auto] | S | Benchmark the condition estimate: its cost next to the LU factorization for n = 100, 500, 1000 in the kernels benchmark | T155, T047 | Benchmark runs; the estimate costs under 10% of the factorization at n = 500 (asserted on solve counts, not time) | todo |
| T047 | [auto] | S | Benchmark harness (`criterion`) for the kernels | T046 | `cargo bench` runs | done (2026-12-06, `task/T047-benchmarks`; criterion benches for vorvelc, vinfab, cdcl, vvor (serial/parallel), LU; run once by cargo test) |
| T071 | [auto] | S | Freestream velocity and its alpha/beta derivatives (`aero.f` VINFAB) | T031, T051 | Probe values match to 1e-14; derivatives checked by finite differences | done (2026-12-06, `task/T071-vinfab`; `ravl_aero::vinfab`; 229 probe rows) |
| T072 | [auto] | S | Vortex-kernel probe data: VORVELC and VVOR outputs for 50+ random and edge-case segments (points on the segment, in the core, far away, Mach 0 and 0.8) | T051 | Probe files committed | done (2026-12-06, `task/T072-vortex-probes`; `vorvelc` (111 calls) and `vvor` (33 lattices) probes) |
| T139 | [auto] | S | Body-kernel probe data: SRDVELC outputs (source and doublet velocities) for 50+ random and edge-case line segments (points on the axis, in the core, far away, Mach 0 and 0.8) | T051 | Probe file committed; reference CI reproduces it | done (2026-12-06, `task/T139-srdvelc-probe`; probe srdvelc: 134 rows (27 hand cases at Mach 0 and 0.8, 40 random pairs with the segment reversed); srdvelc_probe_data.rs checks the 0/0 cases, reversal, y-mirror and far-field source on AVL's own numbers) |
| T144 | [auto] | S | Body-influence probe data: VSRD outputs for 20+ small body-line setups (one and two bodies, with and without y and z images, Mach 0 and 0.8) | T051 | Probe file committed; reference CI reproduces it | done (2026-12-06, `task/T144-vsrd-probe`; probe vsrd: 30 setups (2 geometries x 2 Mach x 7 symmetry pairs, plus SRCORE 0 and -0.1), 720 velocity rows; vsrd_probe_data.rs checks completeness and that the y, z and yz images add up linearly as VSRD sums them) |
| T073 | [auto] | M | Source and doublet line velocity for bodies (`aic.f` SRDVELC) | T045 | Probe values match to 1e-12 | todo |
| T074 | [auto] | S | Body source/doublet strength setup (SRDSET) | T073, T043 | Matches the Fortran for `bd` | todo |
| T075 | [auto] | M | Body influence on the control points (VSRD) | T074 | Matches the Fortran for `bd` to 1e-12 | todo |
| T076 | [auto] | S | LU factor and solve wrapper on `faer` (replaces LUDCMP/BAKSUB) | T051 | Matches the Fortran solve on random matrices to 1e-12 | done (2026-12-06, `task/T076-lu-faer`; faer partial-pivot LU; within 5.2e-15 of AVL's LAPACK and matrix.f solvers on 31 probe systems) |
| T077 | [auto] | S | Solver reference dump: extend the Fortran driver to write the AIC matrix and unit-solution circulations for `vanilla`, `plane` and `bd` | T185 | Dump reproducible in reference CI | todo |
| T078 | [auto] | M | Influence (AIC) matrix assembly in parallel with `rayon` (`asetup.f` SETUP) | T046, T044, T077 | Matches the Fortran AIC to 1e-12 | todo |
| T079 | [auto] | M | Unit solutions for freestream and rotation rates (GUCALC) | T078, T076 | Circulations match the dump to 1e-10 | todo |
| T080 | [auto] | S | Control and design-variable unit solutions (GDCALC) | T079, T042 | Matches the dump for `b737` controls | todo |
| T081 | [auto] | S | Circulation for a flight state from the unit solutions (GAMSUM) | T079 | Matches the dump | todo |
| T082 | [auto] | S | Induced velocities at the bound vortices (VELSUM) | T081 | Matches the dump | todo |
| T083 | [auto] | M | Strip and surface forces (SFFORC, part 1: forces) | T082 | Matches AVL's FS output for `vanilla` | todo |
| T084 | [auto] | M | SFFORC part 2: moments, strip cl/cd/cm and spanwise loading | T083 | Matches AVL's FS output for `vanilla` and `plane` | todo |
| T085 | [auto] | S | Profile drag per strip from CD(CL) polars (`cdcl.f`) | T083, T020, T127 | Matches AVL for `testcdcl-section` and `testcdcl_surface` | todo |
| T127 | [auto] | S | Port `cdcl.f` CDCL (the 4-piece CD(CL) polar and its slope dCD/dCL) | T051 | Bit-identical to a Fortran probe on 200+ CL values over the polars of every sample with `CDCL`, including CL exactly at the 3 break points, beyond both stall points, and degenerate polars (equal CL values, zero drag) | done (2026-12-06, `task/T127-cdcl`; `ravl_aero::cdcl`; bit-identical on 432 probe rows; AVL's stall-join slope jump noted) |
| T086 | [auto] | M | Body forces (BDFORC) | T075, T082 | Matches AVL's FB output for `bd` | todo |
| T087 | [auto] | M | Trefftz-plane induced drag (`atpforc.f` TPFORC, PGMAT) | T081 | CDi matches AVL for `vanilla` and `ellip` | todo |
| T088 | [auto] | S | Total forces and stability-axis moments (AERO) | T084, T085, T086, T087 | Matches FT totals for `vanilla` | todo |
| T089 | [auto] | S | List the reference cases whose run case needs no trim (only direct alpha, beta and rates), for the Phase 3 force checks | T182 | List committed with a test that re-derives it | todo |
| T147 | [auto] | S | Mach range check on run cases: a `.run` case with Mach >= 1 or negative is reported with the case number and the `prandtl_glauert` error text instead of running | T182, T143 | Exact error text for Mach 1.0, 1.5 and -0.2 in a run file; valid Mach 0 to 0.99 cases parse unchanged | todo |
| T090 | [auto] | M | Force check: CL, CD, CY, Cl, Cm, Cn match AVL's FT output to 1e-6 for every untrimmed reference case | T088, T089, T060 | All listed cases match | todo |
| T091 | [auto] | S | `criterion` benchmark of the full solve for `b737`, compared with AVL's run time | T088, T047 | Benchmark runs; timing table in the PR | todo |

## Phase 4: Trim and stability derivatives

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T092 | [auto] | M | Run-case constraint model: which variable is driven by which constraint (CONSET) | T057 | Unit tests for every constraint AVL offers | todo |
| T093 | [auto] | M | Newton trim loop (EXEC) | T088, T092 | Trims `plane` to AVL's alpha within 1e-8 | todo |
| T094 | [auto] | S | Level and banked flight setup C1 (TRMSET) | T093 | Matches AVL for `plane` and `b737` run cases | todo |
| T095 | [auto] | S | Looping flight setup C2 (TRMSET) | T094 | Matches AVL for a looping case | todo |
| T096 | [auto] | M | Stability-axis derivatives (DERMATS) | T088 | Matches ST output for `vanilla` to 1e-6 | todo |
| T097 | [auto] | S | Body-axis derivatives (DERMATB) | T096 | Matches AVL's SB output for `vanilla` | todo |
| T098 | [auto] | S | Neutral point and spiral-stability parameter | T096 | Matches ST output for all untrimmed cases | todo |
| T099 | [auto] | S | Hinge moments (OUTHINGE) | T084, T080 | Matches AVL's HM output for `b737` | todo |
| T100 | [auto] | S | Spanwise shear and bending moment (`getvm.f` OUTVM) | T084 | Matches AVL's VM output for `vanilla` | todo |
| T101 | [auto] | M | Derivative check: every ST value matches AVL to 1e-6 for all samples | T093, T096, T097, T098 | All samples match | todo |
| T102 | [auto] | S | MRF writers for FT and ST, so RAVL files diff directly against AVL's | T088, T096 | Byte-identical to AVL for `vanilla` except the version line | todo |

## Phase 5: Flight dynamics

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T103 | [auto] | S | 3x3 utilities M3INV, RATEKI3, ROTENS3 (`autil.f`) | T031, T051 | Probe values match to 1e-14 | done (2026-12-06, `task/T103-autil3`; `ravl_dyn::autil`; M3INV bit-identical on 71 matrices) |
| T104 | [auto] | M | Apparent mass and inertia (APPGET) | T044, T027 | Matches the "Apparent mass, inertia" block in AVL's log for all 10 mass samples | todo |
| T105 | [auto] | M | Linear system matrices A and B (SYSMAT, APPMAT) | T096, T103, T104 | Matches the Fortran matrices for `plane` to 1e-8 | todo |
| T106 | [auto] | S | Eigenvalues with `faer` (replaces EIGSOL and EISPACK) | T105 | Matches `plane.eig` to its 8 printed digits | todo |
| T107 | [auto] | S | Eigenvalue check against every reference `.eig` file | T106 | All samples match | todo |
| T108 | [auto] | S | Mode naming (short period, phugoid, Dutch roll, roll, spiral) with frequency, damping ratio and time to half or double amplitude | T106 | Correct names for `plane`, `b737`, `supra` | todo |
| T109 | [auto] | M | Linear time response to step and doublet control inputs | T105 | Matches an analytic 1-DoF case to 1e-9 | todo |
| T110 | [auto] | S | Independent check of the time response: modal solution against numerical integration | T109 | Agree to 1e-6 for `plane` | todo |

## Phase 6: CLI release v0.1

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T111 | [auto] | S | `ravl` CLI skeleton with `clap`: subcommands, `--help`, `--version` | T003 | `assert_cmd` tests | todo |
| T112 | [auto] | S | `ravl check <file.avl>`: parse and list warnings, surfaces and bodies | T111, T060 | Snapshot tests for 3 samples | todo |
| T113 | [auto] | S | `ravl mass <file.mass>`: print AVL's mass summary | T111, T027 | Output equals AVL's log text for all 10 mass samples | todo |
| T114 | [auto] | M | `ravl run`: run the cases of a `.run` file and print AVL-style totals | T111, T093 | Totals match FT output for `plane` | todo |
| T115 | [auto] | S | `--json` output for `ravl run` | T114 | JSON schema snapshot test | todo |
| T116 | [auto] | S | `ravl modes`: eigenvalues and the mode table | T111, T108 | Snapshot test for `plane` | todo |
| T117 | [auto] | S | Release workflow: build Windows, macOS and Linux binaries on a version tag and attach them to a GitHub Release | T005 | Workflow passes on a test tag in a dry run | todo |
| T132 | [auto] | S | Shell completions and a man page for `ravl` (`clap_complete`, `clap_mangen`), built by a `cargo xtask`-style binary | T111 | Generated files for bash, zsh, fish and PowerShell are non-empty and list every subcommand; man page snapshot test | todo |
| T156 | [auto] | S | `ravl --version`: RAVL version, the AVL version it ports (3.52) and the GPL-3.0 line | T111 | Exact output test | todo |
| T163 | [auto] | S | `ravl check <file.avl>`: parse the file and print warnings and errors with line numbers; exit code 0 or 1 | T111 | Exact output and exit code for a clean sample, a file with warnings and a broken file | todo |

## Phase 7: GUI to v1.0

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T118 | [auto] | S | `ravl-app` window skeleton with `eframe` (title, menu bar, About box); CI builds it on all three systems | T003 | CI green; unit test of the app state | todo |
| T119 | [auto] | S | Open an `.avl` file in the app and list its surfaces and sections in a side panel | T118, T060 | App-state tests | todo |
| T120 | [auto] | M | 3D viewport (`wgpu` through `eframe`) drawing section leading and trailing edges, with orbit and zoom | T119, T037 | Screenshot test in CI | todo |
| T121 | [auto] | S | Reload the file automatically when it changes on disk (`notify`) | T119 | Test with a temporary file | todo |
| T135 | [auto] | S | Ribbon toolbar in the Siemens style (`docs/gui-look.md`): tabs File, Geometry, Analysis, Results, View with grouped labelled buttons wired to placeholder actions | T118 | UI test: every button has a label, tooltip and action id; tab switch shows the right groups | todo |
| T136 | [auto] | S | Project tree panel docked on the left (input data and results, icon per item type); selection is shared app state | T118 | Unit test: the tree built from a loaded sample lists every surface, body and run case | todo |
| T137 | [auto] | S | Colour legend widget for contour plots: vertical scale bar, min/max and tick labels, rainbow and blue-white-red maps | T118 | Unit tests: colour at min, max and middle values exact; tick labels formatted like the Siemens example | todo |
| T138 | [auto] | S | Viewport styling: light grey gradient background, orientation triad in the lower-left corner, document tab above | T120 | Screenshot test renders without error; triad axes follow the camera rotation (unit test on the matrix) | todo |
| T131 | [auto] | S | App settings kept between runs (window size, recent files, dark or light theme) with `eframe` storage | T118 | Unit test: settings save and load round trip; missing or corrupt settings fall back to defaults | todo |

## Phase 8b: Theory cross-check

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T122 | [auto] | S | `docs/theory/` folder with a page template and the first page: input files and units | – | Page renders; links checked | todo |
| T123 | [auto] | S | Elliptic-wing test geometry generator (elliptic chord, any aspect ratio) for analytic checks | T029 | Generated files parse; area and span exact | todo |
| T130 | [auto] | S | Theory page: the horseshoe vortex and the Biot-Savart law as AVL uses them (VORVELC, finite core, Prandtl-Glauert), with references | T122 | Page builds; every formula names its Fortran routine and line | todo |
| T133 | [auto] | S | Theory page: the CD(CL) drag polar of `cdcl.f` with a plot of every sample polar | T122, T127 | Page builds; plotted points come from the ported function | todo |
| T148 | [auto] | S | Theory note on the CDCL slope jump found in T127: dCD/dCL jumps at CLpos and CLneg because the stall branch divides by (CLpos - CLmin) or (CLmin - CLneg); page shows the jump size for every sample polar | T133 | Page builds; a test recomputes each listed jump from `ravl_aero::cdcl` to 1e-12 | todo |
| T149 | [auto] | S | Analytic check: a high-aspect-ratio rectangular wing's lift slope CLa scales with Mach as the Prandtl-Glauert rule predicts (CLa(M) / CLa(0) against the lifting-line formula with beta) | T090, T123 | Within 1% for Mach 0.2, 0.4, 0.6, 0.7 | todo |

## Phase 9: Bridge to CFD and FEM (STL export)

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T124 | [auto] | S | Closed airfoil section outline (sharp or blunt trailing edge) ready for lofting | T036 | Unit tests: closed, counter-clockwise, no duplicate points | todo |
| T125 | [auto] | M | Lofted watertight triangle mesh of one wing surface with closed tips | T124, T069, T037 | Mesh is closed and manifold; volume matches the analytic value for a rectangular NACA 0012 wing | todo |
| T126 | [auto] | S | Binary and ASCII STL writer with named solids (patches) | T003 | Round trip with a small reader; file sizes exact | todo |
| T158 | [auto] | S | NACA 4-digit closed-trailing-edge variant (last thickness coefficient -0.1036) for watertight lofting, next to AVL's open one | T034 | Thickness exactly 0 at x = 1; matches published ordinates of NACA 0012 to 1e-6 | todo |
| T164 | [auto] | S | Standard NACA 4-digit mean line for the STL shape: z = c(2px - x²)/p² ahead of the maximum-camber position, z = c at x = p (AVL's `XLASEC/ZLASEC` use a different formula ahead of p and set ZF = 0 at x = p; see `ravl_geom::naca`) | T034 | Matches published NACA 2412 and 4412 ordinates to 1e-6; slope and thickness unchanged from AVL's | todo |
| T129 | [auto] | S | Watertight-mesh checker for STL output: every edge shared by exactly two triangles in opposite directions, no zero-area triangles, outward normals (positive enclosed volume) | T126 | Passes for a closed cube and a sphere; fails with the exact reason for a cube with a missing face, a flipped face and a duplicated triangle | todo |

## Things only Kaishi can provide

| ID | Tag | Size | Task | Deps | Check | Status |
|---|---|---|---|---|---|---|
| T048 | [needs-you] | – | Decide the overnight policy: may Claude merge green PRs to `main` itself, or should it leave PRs for your review? And the maximum number of tasks per night (default 10) | – | Answer recorded in `CLAUDE.md` | done (2026-12-06: up to 25 tasks a night; PRs wait for Kaishi's review, no self-merge; superseded on 2026-12-06 by the rules in `CLAUDE.md`) |
| T049 | [needs-you] | – | Share the `.avl`, `.mass` and `.run` files of the airplanes you actually work on, so they become test cases | – | Files added under `tests/data/user/` | done (2026-12-06: Kaishi chose to test with the AVL 3.52 sample files for now, already in `reference/avl-3.52/runs/` with outputs from the real AVL build; own airplanes can come later) |
| T050 | [needs-you] | – | Before Phase 7 (GUI): send screenshots or names of apps whose look and feel you like | – | Notes added to the roadmap | done (2026-12-06: like Siemens CFD tools such as Simcenter FloEFD for NX; notes in `docs/gui-look.md`) |
