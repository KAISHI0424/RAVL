# Element loads for a structural model

RAVL can hand the aerodynamic load of each vortex to a structural (FEM)
model. This is RAVL's own feature; AVL computes the same forces inside
`SFFORC` but only prints their sums.

## What a load is

For each vortex of the lattice, `ravl_aero::loads::element_loads` returns
an `ElementLoad`:

- `force`: SFFORC's `FGAM = 2 GAM (VEFF x G)`, the bound leg's force per
  unit dynamic pressure, in geometry axes (x aft, y right, z up);
- `point`: where it acts, the bound leg's midpoint (`RV`), the point
  SFFORC takes its moments about;
- `surface`, `strip`, `vortex`: where it sits in the mesh (from 0, image
  surfaces included).

`ravl_aero::loads::scaled` multiplies the forces by a dynamic pressure
`q` (newtons with `q` in pascals and the mesh in metres) and refuses a
negative or non-finite `q` (`ScaleError`). `ravl_aero::loads::resultant`
sums loads and their moment about a point.

The forces come from `Prepared::vortex_forces` (AVL's numbers bit for
bit), `Prepared::vortex_forces_fast` (about 20 times faster on b737, equal
to round-off) or `Prepared::vortex_forces_batch` (many states in
parallel).

## What the totals add

A surface's totals (`CFSURF`, `CMSURF`) are its element loads summed,
plus:

- the viscous drag of strips with a `CDCL` polar:
  `ravl_aero::loads::viscous_loads` gives it as one `ViscousLoad` per such
  strip, at the strip's quarter-chord point, along the onset velocity
  there; `ElementLoad::from` turns it into an `ElementLoad` (with
  `vortex` set to `usize::MAX`) so both kinds sum together;
- the trailing legs' forces when OPER's option `T` (`LTRFORCE`) is on; it
  is off by default.

The bodies' forces (`CFBODY`) are separate from the surfaces'.
`Prepared::body_loads` gives them per segment of each body's source line
as `BodyLoad`s (BDFORC's per-segment force per unit dynamic pressure, at
the segment's midpoint); each body's loads sum to its totals.

`Prepared::loads` returns every load of a state at once (surface,
viscous and body `Load`s, in that order); the totals add only the
baseline drag `CDo` and, with `IYSYM = 1`, the mirror half.
`Prepared::loads_with_polars` does the same with each strip's profile
drag from RAVL's section polars (`viscous_loads_with`, every strip asked,
none for a strip the polars do not cover) instead of `CDCL`;
`PolarSession::loads` calls it with a session's polars (docs/polars.md).
Section pitching moments are couples, so they give no load there.

`ravl loads --polars FILE --couples` (T1118) adds one `couple` load per
strip with a section moment, after every other load: RAVL's own CSV
kind (`Load::Couple`, `CoupleLoad`), not one AVL has. Its point is the
strip's quarter-chord point (at the leading edge's y and z) and the
three force columns hold the couple's moment per unit dynamic pressure
(times `--q`): the section's `cm |V_eff|^2` about the strip's spanwise
axis times the strip's area and chord, the term the solve adds to the
strip's moments (`ravl_aero::sfforc::section_moment`). A couple's moment
is the same about every point, so a structural model applies it at the
node it likes. With the couples the loads' moment about the reference
point (`--resultant` sums each couple's moment, with no force; T1271:
with `--polars` it prints the `couple` line even without `--couples`,
zero when the polars hold no section moments) equals
the solve's `Cl`, `Cm` and `Cn` times `Sref` and `Bref` or `Cref`
(geometry axes: x and z reversed); without them the section moments are
missing from it. `--resultant` ends with a `coefficients` line (T1301):
the total in AVL's body axes over `q Sref` plus the run case's `CDo`
along the wind (`CX`, `CY`, `CZ`; `CDo` is no load) and over
`q Sref Bref` or `q Sref Cref` (`Cl`, `Cn`; `Cm`), the numbers the FT
listing prints.

```console
$ ravl loads test.avl --polars test.polars --couples --resultant
```

## Writing a file

`ravl_aero::loads::write_csv` writes loads of every kind as CSV
(`CSV_HEADER`, then one line per `Load`: `surface`, `viscous`, `body` or
`couple`,
its indices, point and force, numbers that read back to the same bits)
and `ravl_aero::loads::read_csv` reads them back (`CsvError`).

```rust
use ravl_aero::loads::{Load, element_loads, read_csv, resultant, scaled, write_csv};
use ravl_aero::{OperatingPoint, Prepared, references};
use ravl_geom::{Vec3, mesh::Mesh};

let dir = ravl_testdata::runs_dir();
let path = dir.join("plane.avl");
let case = ravl_io::case::load(&path).unwrap();
let latin1 = ravl_io::text::decode(&std::fs::read(&path).unwrap()).latin1;
let mesh = Mesh::from_avl(&case.avl, &dir, latin1).unwrap();
let h = &case.avl.header;
let prep = Prepared::new(&case.avl, &mesh, h.mach, h.xyz_ref, h.xyz_ref).unwrap();
let point = OperatingPoint {
    alpha: 5f64.to_radians(),
    beta: 0.0,
    wrot: Vec3::new(0.0, 0.0, 0.0),
    delcon: vec![0.0; mesh.n_controls],
    mach: h.mach,
    xyz_ref: h.xyz_ref,
    cdref: h.cdp_used(),
};
let loads = element_loads(&mesh, &prep.vortex_forces(&mesh, &point, &[]).unwrap());

// At 30 m/s at sea level.
let q = 0.5 * 1.225 * 30.0 * 30.0;
let newtons = scaled(&loads, q).unwrap();
let rows: Vec<Load> = newtons.iter().copied().map(Load::Surface).collect();
let csv = write_csv(&rows);
assert_eq!(read_csv(&csv).unwrap(), rows);

// plane has no drag polar, so the loads sum to the surfaces' totals.
let sol = prep.solve(&case.avl, &mesh, &point, &[]).unwrap();
let (f, _) = resultant(&newtons, h.xyz_ref);
let cf_z: f64 = sol.surfaces.iter().map(|s| s.cf.z).sum();
let want = q * references(h).sref * cf_z;
assert!((f.z - want).abs() <= 1e-12 * want.abs());
```

## Tests

- `element_loads.rs`: the surfaces' sums and moments equal their totals
  on six samples; the point of application matters; a generated wing.
- `element_loads_scaled.rs`: sums at a dynamic pressure; refused values.
- `element_loads_csv.rs`: round trips, the exact line and errors.
- `body_loads.rs`: each body's loads sum to its totals on bd, bd2 and
  bdc; none without bodies.
- `prepared_loads.rs`: every load of a state sums to the totals on bd,
  testcdcl-section and plane.
- `viscous_loads.rs`: element plus viscous loads sum to the totals on
  the two samples with a polar; none without one.
- `vortex_forces_fast.rs`, `vortex_forces_batch.rs`: the fast and batch
  forces.

## From the command line

`ravl loads FILE.avl [--case N] [--q PA] [-o OUT.csv [--force]]` solves
run case `N` (default 1) of the `.run` file beside `FILE.avl`, trimming
it from a fresh session when it needs trim as `ravl solve` does, and
writes `Prepared::loads` of that state as `write_csv` does. `--q` (default
1) multiplies every force; a negative, NaN or infinite value is refused
with exit code 2.
