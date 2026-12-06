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
| Phase 0: Setup and reference data | 19 | 3 | 0 | 0 | 22 |
| Phase 1: Reading input files | 45 | 11 | 0 | 1 | 57 |
| Phase 2: Geometry and mesh | 23 | 15 | 0 | 3 | 41 |
| Phase 3: Aerodynamic solver | 20 | 19 | 0 | 1 | 40 |
| Phase 4: Trim and stability derivatives | 0 | 11 | 0 | 0 | 11 |
| Phase 5: Flight dynamics | 1 | 7 | 0 | 0 | 8 |
| Phase 6: CLI release v0.1 | 6 | 12 | 0 | 0 | 18 |
| Phase 7: GUI to v1.0 | 0 | 9 | 0 | 0 | 9 |
| Phase 8b: Theory cross-check | 2 | 14 | 0 | 0 | 16 |
| Phase 9: Bridge to CFD and FEM (STL export) | 0 | 6 | 0 | 0 | 6 |
| Things only Kaishi can provide | 3 | 0 | 0 | 0 | 3 |
| **All** | **119** | **107** | **0** | **5** | **231** |
<!-- status:end -->

## License

RAVL is free software, licensed under the GNU General Public License, version 3 (GPL-3.0).
See [`LICENSE`](LICENSE). AVL itself is released under the GNU GPL (version 2 or later),
which allows this GPL-3.0 port.
