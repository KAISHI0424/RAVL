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
| Phase 0: Setup and reference data | 22 | 0 | 0 | 0 | 22 |
| Phase 1: Reading input files | 82 | 1 | 0 | 3 | 86 |
| Phase 2: Geometry and mesh | 93 | 5 | 0 | 9 | 107 |
| Phase 3: Aerodynamic solver | 61 | 24 | 0 | 7 | 92 |
| Phase 4: Trim and stability derivatives | 11 | 15 | 0 | 3 | 29 |
| Phase 5: Flight dynamics | 1 | 14 | 0 | 3 | 18 |
| Phase 6: CLI release v0.1 | 21 | 17 | 0 | 0 | 38 |
| Phase 7: GUI to v1.0 | 0 | 9 | 0 | 0 | 9 |
| Phase 7a: VS Code extension | 19 | 1 | 0 | 0 | 20 |
| Phase 8b: Theory cross-check | 13 | 6 | 0 | 0 | 19 |
| Phase 9: Bridge to CFD and FEM (STL export) | 24 | 12 | 0 | 2 | 38 |
| Things only Kaishi can provide | 3 | 2 | 0 | 0 | 5 |
| **All** | **350** | **106** | **0** | **27** | **483** |
<!-- status:end -->

## License

RAVL is free software, licensed under the GNU General Public License, version 3 (GPL-3.0).
See [`LICENSE`](LICENSE). AVL itself is released under the GNU GPL (version 2 or later),
which allows this GPL-3.0 port.
