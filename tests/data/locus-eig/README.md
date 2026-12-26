# A root locus of `volar locus --eig` in AVL's MODE menu (T3141)

`volar locus plane.avl --speed 10:30:27 --eig locus.eig` writes 27 speeds as
run cases of an eigenvalue file. Plain AVL 3.52 (`tools/build_avl.sh`) read it:

```
cd <a copy of plane.avl, .mass and .run with locus.eig>
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < plane-locus.keys
```

- `plane-locus.keys`: MODE's `D` with `locus.eig` ("Overlay plotting
  enabled"), `N`, `P`, and `H`, which writes the plot to `plot.ps`.
- `plane-overlay.txt`: the lines of that `plot.ps` which the same session
  without `D` does not have: a plus sign (two strokes) for each root with an
  imaginary part of at least -1e-4, in the plot's units.

`crates/volar-cli/tests/locus_eig.rs` compares the signs' places with the
roots.
