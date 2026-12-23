# Validation cases (T1598, improvement plan V1)

Each `*.toml` file is one case: a `[case]` table naming the model (an
`.avl` file in this folder), its kind (`analytic` or `measured`), its
source, and the angles of attack (degrees) to solve; and one `[[expect]]`
table per checked quantity (`CLa` and `Cma` per radian, `e` the Trefftz
span efficiency, `Xnp` the neutral point), with the expected value, a
relative band, and optionally a source of its own. Every case names its
source; the files are read by `volar_io::validation::read_case`.
Measured data (NACA reports, T1049) and the Warren-12 planform (T1599)
join later.
