# `volar sweep --models` (T1552)

`b737.toml` sweeps b737's second wing section's chord with `Sref` following it.
`model-1.avl` and `model-2.avl` are the two models `volar sweep b737.toml
--models out` writes for it (run next to copies of b737's `.avl`, `.mass`,
`.run` and `a1.dat`), and `ft-1.txt` and `ft-2.txt` what AVL 3.52 gives for
them at the sweep's points with alpha 2, in the folder written
(`avl model-1.avl`; `oper`, `a a 2`, `x`, `ft ft-1.txt`).
`crates/volar-cli/tests/sweep_models.rs` compares both with VOLAR.
