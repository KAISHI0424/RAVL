# Parametric sweeps

RAVL solves many states of one geometry quickly (improvement plan Wave
B). This page shows the library path and `ravl grid`, its command line
(below); a sweep file comes later.

## The pieces

- `Prepared::new` builds what does not depend on the state once: the
  influence matrix, its LU factors, the unit solutions, the velocity
  matrices. On b737 that is most of a 0.5 s solve.
- `Prepared::solve` gives AVL's numbers bit for bit at any state of the
  same Mach number and reference point (about 21 ms on b737);
  `Prepared::solve_fast` uses the unit solutions' velocities (about 1 ms,
  equal to round-off); `Prepared::solve_batch` runs `solve_fast` over many
  states in parallel.
- `ravl_aero::sweep::row` turns a state and its result into a `SweepRow`
  (inputs, then the `OUTPUTS` columns: CL, CD, CY, Cl, Cm, Cn, CLff,
  CDff, CYff, e); `ravl_aero::sweep::row_with_derivatives` adds the
  `DERIVATIVES` columns (CLa, CYb, Clp, Cmq, Cnr, Cma, as `ST` prints them,
  from `ravl_aero::sweep::derivative_values`).
- `ravl_aero::sweep::table_csv` writes the rows as CSV (`header` or
  `header_with`, one line per state, numbers that read back to the same
  bits, a failed state with empty outputs and its error text) and
  `ravl_aero::sweep::read_table_csv` reads it back (`TableError`).
- `ravl_aero::sweep::grid` builds a full-factorial set of states from a
  base state and `SweepAxis` lists (a `SweepVariable`: alpha, beta, a
  rate component or a control by name; the first axis changes slowest;
  `GridError` for an unknown control).
- `ravl_aero::sweep::solve_grid` solves any set of states, building one
  `Prepared` per (Mach number, reference point) pair, so `Mach` and
  `Xref` axes work too; on the fast path without bodies it factors once
  per Mach number and moves that setup to each reference point
  (`Prepared::moved_to`).
- `ravl_aero::listings::batch_mrf` writes one of AVL's MRF files per
  state, and `Prepared::loads` gives each state's element loads
  (`docs/loads.md`).

## Example

```rust
use ravl_aero::sweep::{read_table_csv, row_with_derivatives, table_csv};
use ravl_aero::{AxisOptions, OperatingPoint, Prepared, references, solve};
use ravl_geom::{Vec3, mesh::Mesh};

let dir = ravl_testdata::runs_dir();
let path = dir.join("plane.avl");
let case = ravl_io::case::load(&path).unwrap();
let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap();
let h = &case.avl.header;
let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();

// Alpha from -4 to 10 degrees.
let points: Vec<OperatingPoint> = (-4..=10)
    .map(|deg| OperatingPoint {
        alpha: f64::from(deg).to_radians(),
        beta: 0.0,
        wrot: Vec3::new(0.0, 0.0, 0.0),
        delcon: vec![0.0; mesh.n_controls],
        mach: h.mach,
        xyz_ref: h.xyz_ref,
        cdref: h.cdp_used(),
    })
    .collect();
let sols = prep.solve_batch(&case.avl, &mesh, &points, &[]);
let refs = references(h);
let rows: Vec<_> = points
    .iter()
    .zip(&sols)
    .map(|(p, s)| row_with_derivatives(p, s, refs, AxisOptions::default()))
    .collect();
let csv = table_csv(&rows).unwrap();
println!("{csv}");

// Each row's CL is a single solve's, to round-off.
let back = read_table_csv(&csv).unwrap();
for (p, r) in points.iter().zip(&back) {
    let cl = r.result.as_ref().unwrap()[0];
    let single = solve(&case.avl, &mesh, p, &[]).unwrap().totals.loads.cl;
    assert!((cl - single).abs() <= 1e-12 * single.abs().max(1.0));
    // CLa of a wing below stall.
    assert!(r.derivatives.unwrap()[0] > 1.0);
}
```

## From the command line

`ravl grid FILE.avl --vary VAR=FROM:TO:COUNT ...` runs `grid` and
`solve_grid` about a run case's state (trimmed first when the case needs
it, as `ravl solve` trims) and prints `table_csv`. The variables are
`alpha` and `beta` (degrees), the rotation rate `wx`, `wy`, `wz` (geometry
axes, per unit speed and length), `mach`, `xref` and the controls by name
(degrees); `--fast` takes the fast path, `--derivatives` adds the
derivative columns, `--states TABLE.csv` solves the states a table lists
again (`read_table_csv`), and a state that fails keeps its error in the
table (exit code 1). Recipes are in [cli-recipes.md](cli-recipes.md#grids-of-states).

## Tests

- `prepared_batch.rs`, `prepared_fast.rs`: the batch and the fast path.
- `sweep_table.rs`: the table round-trips; exact header and errors.
- `sweep_derivatives.rs`: the derivative columns equal the `ST`
  listing's.
- `sweep_grid.rs`: grid order, counts and errors.
- `sweep_solve_grid.rs`: Mach and Xref sweeps against single solves.
- `prepared_moved.rs`: a moved setup against a fresh one.
- `batch_listings.rs`: one MRF file per state.
