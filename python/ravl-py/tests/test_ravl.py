"""T805: the `ravl` Python module (load, prepare, evaluate).

Every state of a `ravl grid` table (the `ravl` program's exact solves)
evaluated from Python equals the table's numbers bit for bit, one by one
and as a batch; errors name what was wrong.

Run with `maturin develop --release` then `pytest tests` in
python/ravl-py; the `ravl` program is taken from RAVL_BIN or the
workspace's target/release/ravl.
"""

import csv
import io
import math
import os
import pathlib
import subprocess

import pytest

import ravl

ROOT = pathlib.Path(__file__).resolve().parents[3]
RUNS = ROOT / "reference" / "avl-3.52" / "runs"
RAVL = os.environ.get("RAVL_BIN", str(ROOT / "target" / "release" / "ravl"))

# Samples with controls, with a fuselage body (bd), and with y symmetry.
SAMPLES = ["plane", "supra", "bd", "b737"]


def grid(sample, *vary, fast=False):
    args = [RAVL, "grid", str(RUNS / f"{sample}.avl"), "-q"] + (["--fast"] if fast else [])
    for v in vary:
        args += ["--vary", v]
    out = subprocess.run(args, check=True, capture_output=True, text=True).stdout
    return list(csv.DictReader(io.StringIO(out)))


def state(row, n_controls):
    return {
        "alpha": float(row["alpha"]),
        "beta": float(row["beta"]),
        "wrot": [float(row["wx"]), float(row["wy"]), float(row["wz"])],
        "delcon": [float(row[f"d{i + 1}"]) for i in range(n_controls)],
    }


def same(a, b):
    """Bit for bit (NaN equals NaN)."""
    return a == b or (math.isnan(a) and math.isnan(b))


@pytest.mark.parametrize("sample", SAMPLES)
def test_states_equal_ravl_grid_bit_for_bit(sample):
    rows = grid(sample, "alpha=-2:6:3", "beta=0:4:2")
    assert len(rows) == 6
    model = ravl.load(RUNS / f"{sample}.avl")
    setup = model.prepare(case=1)
    n = len(model.controls)
    states = [state(r, n) for r in rows]
    batch = setup.evaluate_batch(states)
    assert len(batch) == len(rows)
    for k, (row, s, b) in enumerate(zip(rows, states, batch)):
        assert row["error"] == ""
        one = setup.evaluate(**s)
        assert list(one) == ravl.OUTPUTS
        for name in ravl.OUTPUTS:
            want = float(row[name])
            assert same(one[name], want), (sample, k, name, one[name], want)
            assert same(b[name], one[name]), (sample, k, name)


@pytest.mark.parametrize("sample", SAMPLES)
def test_fast_states_equal_ravl_grid_fast_bit_for_bit(sample):
    rows = grid(sample, "alpha=-2:6:3", "beta=0:4:2", fast=True)
    model = ravl.load(RUNS / f"{sample}.avl")
    setup = model.prepare(case=1)
    states = [state(r, len(model.controls)) for r in rows]
    batch = setup.evaluate_batch(states, fast=True)
    for k, (row, s, b) in enumerate(zip(rows, states, batch)):
        one = setup.evaluate(**s, fast=True)
        for name in ravl.OUTPUTS:
            want = float(row[name])
            assert same(b[name], want), (sample, k, name, b[name], want)
            assert same(one[name], want), (sample, k, name)


def test_model_and_setup_attributes():
    model = ravl.load(RUNS / "plane.avl")
    assert model.n_cases >= 1
    assert len(model.controls) == 3
    setup = model.prepare(case=1, mach=0.3, xyz_ref=[1.0, 0.0, 0.0], cdref=0.01)
    assert setup.mach == 0.3
    assert setup.xyz_ref == [1.0, 0.0, 0.0]
    assert setup.cdref == 0.01
    # CDo adds to CD only.
    plain = model.prepare(case=1, mach=0.3, xyz_ref=[1.0, 0.0, 0.0], cdref=0.0)
    a, b = setup.evaluate(alpha=0.05), plain.evaluate(alpha=0.05)
    assert a["CD"] != b["CD"]
    assert a["CL"] == b["CL"]


def test_errors_name_the_problem():
    model = ravl.load(RUNS / "plane.avl")
    with pytest.raises(IndexError, match="count from 1"):
        model.prepare(case=0)
    with pytest.raises(IndexError):
        model.prepare(case=99)
    setup = model.prepare()
    with pytest.raises(ValueError, match="delcon holds 1 values; the configuration has 3 controls"):
        setup.evaluate(delcon=[1.0])
    with pytest.raises(ValueError, match='state 1: unknown key "alfa"'):
        setup.evaluate_batch([{"alpha": 0.0}, {"alfa": 0.1}])
    with pytest.raises(ValueError, match="state 0: delcon holds 0 values"):
        setup.evaluate_batch([{"delcon": []}])
    with pytest.raises(OSError):
        ravl.load(RUNS / "no-such-file.avl")
    assert setup.evaluate_batch([]) == []
