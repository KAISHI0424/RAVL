# RAVL

Modern Rust rewrite of the AVL vortex-lattice aerodynamics and flight-dynamics program.

RAVL is a port of [AVL](https://web.mit.edu/drela/Public/web/avl/) 3.52 by Mark Drela and
Harold Youngren (MIT).

## Status

Tasks in [`TASKS.md`](TASKS.md) by roadmap phase. Generated: run
`cargo run -p ravl-testdata --bin readme-status` after changing `TASKS.md`
(a test fails while this table is out of date).

<!-- status:start -->
| Section | Done | Open | Blocked | Split | Total |
|---|---:|---:|---:|---:|---:|
| Phase 0: Setup and reference data | 25 | 0 | 0 | 0 | 25 |
| Phase 1: Reading input files | 83 | 0 | 0 | 3 | 86 |
| Phase 2: Geometry and mesh | 93 | 5 | 0 | 9 | 107 |
| Phase 3: Aerodynamic solver | 87 | 15 | 0 | 7 | 109 |
| Phase 4: Trim and stability derivatives | 66 | 11 | 0 | 3 | 80 |
| Phase 5: Flight dynamics | 1 | 15 | 0 | 3 | 19 |
| Phase 6: CLI release v0.1 | 30 | 22 | 0 | 0 | 52 |
| Phase 7: GUI to v1.0 | 0 | 9 | 0 | 0 | 9 |
| Phase 7a: VS Code extension | 19 | 1 | 0 | 0 | 20 |
| Phase 8b: Theory cross-check | 15 | 7 | 0 | 0 | 22 |
| Phase 9: Bridge to CFD and FEM (STL export) | 39 | 2 | 0 | 2 | 43 |
| Phase 10: Fast iteration (improvement plan, Wave B) | 0 | 25 | 0 | 0 | 25 |
| Things only Kaishi can provide | 3 | 3 | 0 | 0 | 6 |
| **All** | **461** | **115** | **0** | **27** | **603** |
<!-- status:end -->

## License

RAVL is free software, licensed under the GNU General Public License, version 3 (GPL-3.0).
See [`LICENSE`](LICENSE). AVL itself is released under the GNU GPL (version 2 or later),
which allows this GPL-3.0 port.
