# Reference AVL

This folder holds the pinned upstream AVL that RAVL is ported from and checked against.
Do not edit anything here except in a task that says so (see `CLAUDE.md`).

## `avl-3.52/`

- **Program:** AVL 3.52 (09/02/25), by Mark Drela and Harold Youngren, MIT.
  Official site: <https://web.mit.edu/drela/Public/web/avl/>
- **Copied from:** the GPL source mirror <https://github.com/mparadkar225/avl>,
  commit `552992ceff765cf9502b45d2112c5a8437af55b6` ("Import AVL source from MIT").
- **Changes from the mirror:** none, except that macOS metadata files
  (`._*` and `.DS_Store`, 454 files) were removed. Every other file is byte-for-byte as upstream,
  including editor leftovers such as `src/#aero.f#`.
- **License:** AVL is distributed under the GNU General Public License, version 2 or later
  (see `avl-3.52/src/gpl.txt`). The plot library in `avl-3.52/plotlib/` is under the
  GNU Library General Public License (see `avl-3.52/plotlib/GPL-library`). RAVL as a whole
  is GPL-3.0; see the top-level `LICENSE`.

## Updating to a new AVL version

Add a new folder `avl-<version>/` next to this one (keep the old one), record its origin
in this README, and use `docs/porting-map.md` to find the Rust code affected by each changed
Fortran routine.
