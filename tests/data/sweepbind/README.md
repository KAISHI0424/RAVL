# Model paths (T796)

`plane-edit.avl` is `reference/avl-3.52/runs/plane.avl` with four numbers
edited by hand: Sref 12.0 -> 13.0, WING section 2's chord 0.700 -> 0.650,
WING section 1's aileron gain 1.0 -> 0.8, STAB's TRANSLATE x 6.0 -> 6.5.
`bd-edit.avl` is `bd.avl` with the body's TRANSLATE x -12.5 -> -12.0.
`crates/volar-io/tests/avl_bind.rs` sets the same values by path
(`volar_io::avl::set_model_value`) and checks that `write_avl` gives the
same file as the hand edit.
