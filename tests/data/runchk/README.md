# Ill-posed run case in MODE (T845)

`supra-shared.log` is plain AVL 3.52 (built by `tools/build_avl.sh`) run on
the `supra` sample with the keystrokes in `supra-shared.keys`; the
eigenmode command draws a root-locus plot, so it runs under `xvfb-run`:

```
cd reference/avl-3.52/runs
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < ../../../tests/data/runchk/supra-shared.keys \
  > ../../../tests/data/runchk/supra-shared.log
cp /tmp/runchk.eig ../../../tests/data/runchk/supra-shared.eig
```

The session drives beta of run case 2 by CL (alpha already is), selects
all run cases in MODE (`0`), runs `N` and writes the eigenvalues (`W`).
MODE skips case 2 with "** Skipping ill-posed run case" (RUNCHK) and
writes cases 1, 3, 4 and 5. `crates/volar-dyn/tests/runchk.rs` reads both
files.
