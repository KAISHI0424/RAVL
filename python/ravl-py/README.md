# ravl (Python)

RAVL from Python (T805): load a configuration, prepare a setup about a
run case's Mach number and reference point, and evaluate states on it.

```python
import ravl
model = ravl.load("plane.avl")        # plane.run and plane.mass beside it
setup = model.prepare(case=1)         # the run case's Mach, CG and CDo
out = setup.evaluate(alpha=0.05, beta=0.0, wrot=[0, 0, 0], delcon=[0, 0, 0])
out["CL"], out["Cm"]                  # ravl.OUTPUTS: CL CD CY Cl Cm Cn CLff CDff CYff e
setup.evaluate_batch([{"alpha": a} for a in (0.0, 0.05, 0.1)])
```

Angles are radians, `wrot` is the rotation rate in geometry axes per
unit speed and length (AVL's WROT), `delcon` the control deflections in
degrees. `evaluate` and `evaluate_batch` (parallel over the states) give
the `ravl` program's exact solves bit for bit; `fast=True` gives `ravl
grid --fast`'s (equal to round-off).

Build and test (needs Rust and Python 3.9 or later):

```
pip install maturin pytest
cd python/ravl-py
maturin develop --release
cargo build --release -p ravl-cli --manifest-path ../../Cargo.toml
pytest tests
```

The tests compare every state of `ravl grid` tables (plane, supra, bd,
b737) with the module's values bit for bit. This folder is its own Cargo
workspace, so the root workspace's build and tests need no Python.
