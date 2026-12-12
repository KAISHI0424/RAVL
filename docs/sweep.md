# Sweep files

A sweep file describes a parametric sweep in TOML (improvement plan B4,
the format Kaishi chose in T794). `ravl_io::sweep::parse_sweep` reads it;
binding the paths to the model (T796), sampling (T797) and running the
sweep (T798) come later. AVL has no such file: this is a RAVL addition.

```toml
[sweep]
model = "b737.avl"      # required: the .avl file
mass = "b737.mass"      # optional mass file
run = "b737.run"        # optional run file
case = 1                # optional run case, from 1
sampling = "factorial"  # "factorial" (default), "zip" or "lhs"
samples = 20            # "lhs" only, at least 1
seed = 7                # "lhs" only, an integer from 0 to 2^63 - 1
max_points = 10000      # optional: refuse a sweep with more points

[[parameter]]
path = "alpha"
values = [0, 2, 4]

[[parameter]]
path = "beta"
start = -4
stop = 4
count = 5               # evenly spaced, both ends included (at least 2)

[[parameter]]
path = "Wing.section2.chord"
start = 1.0
stop = 0.0
step = -0.25            # from start while not past stop

[output]
columns = ["CL", "CD", "Cm"]
csv = "out.csv"
```

## Rules

- The file holds only the tables `[sweep]`, `[[parameter]]` and
  `[output]`, and each table only the keys above.
- A parameter gives either `values` (a non-empty list of finite numbers)
  or `start` and `stop` with exactly one of `count` and `step`. A `step`
  is nonzero and points from `start` to `stop`; the last value is the
  last one not past `stop` (a slack of 1e-9 of a step lets a bound reached
  by rounding count).
- `sampling = "factorial"` takes every combination; `"zip"` takes the
  k-th values together and needs equal counts; `"lhs"` (a Latin
  hypercube) needs `samples` and `seed`, and each parameter gives only
  `start` and `stop` (`stop` greater).
- `max_points`, when given, is a positive integer: `ravl_aero::sweep::run_sweep_file`
  refuses a sweep with more points (`SweepFile::point_count`) before
  loading the model, naming the count and the key's line.
- `fast`, when given, is `true` or `false`: the solve path
  `run_sweep_file` takes when its caller leaves it open (default `false`).
- A parameter's `path` is swept once; an output column is listed once.
- Every refusal names its line: `line N: <message>`. TOML syntax errors
  keep the TOML parser's message.

## Writing

`ravl_io::sweep::write_sweep` writes a `SweepFile` back in the layout
above (`sampling` always written, one blank line before each table, all
columns on one line), with numbers in Rust's shortest round-trip form, so
`parse_sweep` reads every value back bit for bit. The line numbers a read
gives are the written file's; writing the read-back file again gives the
same bytes. Tests: `crates/ravl-io/tests/sweep_write.rs`.

## Points

`SweepFile::points` lists the sweep's points, one value per parameter in
file order:

- `factorial`: every combination, the last parameter varying fastest;
- `zip`: the k-th values of all parameters together;
- `lhs`: a Latin hypercube of `samples` points: each parameter's range is
  cut into `samples` equal strata with one point in each (at a random
  place in it), the strata shuffled per parameter (Fisher-Yates). The
  random numbers come from SplitMix64 (`ravl_io::sweep::SplitMix64`)
  seeded with `seed`, so a seed gives the same points on every system.

`SweepFile::point_count` gives the number of points without building
them (`None` when it does not fit in a `usize`), so a caller can show
progress or refuse a sweep too large before solving. Tests:
`crates/ravl-io/tests/sweep_point_count.rs`.

## Run-case parameters

`ravl_aero::sweep::bind_points` sets each point's values on a base run
case (`ravl_aero::exec::CaseValues`, in the run file's units) and the
design changes: the names `alpha`, `beta` (degrees), `pb2V`, `qc2V`,
`rb2V`, `Mach` and `CDo` (`RUN_CASE_NAMES`), then the `.avl` file's
control names, then its design names. Any other name is refused with its
parameter's line. `CaseValues::point` gives the operating point, as
`operating_point` does for a run case. Model paths (surfaces, sections)
come in T796.

The tests are `crates/ravl-io/tests/sweep_file.rs`,
`crates/ravl-io/tests/sweep_points.rs` and
`crates/ravl-aero/tests/sweep_bind.rs`.
