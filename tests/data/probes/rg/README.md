# EISPACK RG probe data (T1018)

`matrices.txt`: 54 matrices of 12 by 12, one row per line (Rust's
shortest round-trip numbers). The first 30 are the systems VOLAR's MODE
`N` built in the recorded sessions of `tests/data/modenc` (plane, supra,
bd2, bdc, in the order `mode_nc.rs` replays them, one matrix per listing);
the last 24 are random matrices (seed 1018): dense, sparse (so `BALANC`
isolates rows and columns), with zero lower-left blocks, and with 2 by 2
rotation blocks on the diagonal.

`rg.txt`: AVL 3.52's EISPACK `RG` (`tools/probes/rg/rg.f`, built and run
by `tools/probes/rg/run.sh` against the reference build's
`libeispack.a`) on each matrix: a `listing K ierr E` line, then `WR`,
`WI` of each of the 12 eigenvalues in RG's order, to 18 significant
digits (they read back to the same bits).

`crates/volar-dyn/tests/eispack_rg.rs` checks `volar_dyn::eispack::rg_eigenvalues`
against it bit for bit.
