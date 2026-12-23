# Reference AVL

This folder holds the pinned upstream AVL that VOLAR is ported from and checked against.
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
  GNU Library General Public License (see `avl-3.52/plotlib/GPL-library`). VOLAR as a whole
  is GPL-3.0; see the top-level `LICENSE`.

## `standards/`

- **`MIL-F-8785C.pdf`:** *Military Specification, Flying Qualities of Piloted Airplanes*
  (MIL-F-8785C, 5 November 1980), a US Government specification. This is a 40-page retyped
  copy (Microsoft Word, 1997), not a scan of the 1980 print, so its page numbers differ.
  Kaishi supplied it on 2026-12-20 (T883). `crates/volar-dyn/src/hq.rs` cites its limits by
  section, table and this copy's printed page.

## Updating to a new AVL version

Add a new folder `avl-<version>/` next to this one (keep the old one), record its origin
in this README, and use `docs/porting-map.md` to find the Rust code affected by each changed
Fortran routine.
