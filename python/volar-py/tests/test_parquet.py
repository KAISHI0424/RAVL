"""T2618: the `volar` program's Parquet files, read by another program.

VOLAR writes them with the parquet crate and its own tests read them back
with it; here Apache Arrow's own reader (pyarrow, which pandas and most
notebooks use) reads the files of `volar sweep`, `volar grid` and `volar
polars --parquet`. Every column's name, type and nullability, and every
cell, equals the CSV of the same run bit for bit, with nulls where the
CSV's cells are empty.
"""

import csv
import importlib
import io
import os
import pathlib
import shutil
import struct
import subprocess

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[3]
RUNS = ROOT / "reference" / "avl-3.52" / "runs"
VOLAR = os.environ.get("VOLAR_BIN", str(ROOT / "target" / "release" / "volar"))


@pytest.fixture(scope="module")
def pq():
    """pyarrow's reader; CI installs pyarrow, so there it must be here."""
    if os.environ.get("CI"):
        return importlib.import_module("pyarrow.parquet")
    return pytest.importorskip("pyarrow.parquet")


def volar(folder, *args, code=0):
    out = subprocess.run([VOLAR, *args], cwd=folder, capture_output=True, text=True)
    assert out.returncode == code, (args, out.stderr)
    return out.stdout


def bits(x):
    return struct.pack("<d", x)


def check(pq, file, text, required, integers=(), error=True):
    """`file` holds `text`'s table; the first `required` columns can hold
    no null. Returns the number of nulls among the numbers and of rows
    with a message."""
    header, *rows = csv.reader(io.StringIO(text))
    parquet = pq.ParquetFile(file)
    schema = parquet.schema_arrow
    assert schema.names == header
    for k, field in enumerate(schema):
        want = "int32" if field.name in integers else "double"
        if error and k == len(header) - 1:
            assert field.name == "error"
            want = "string"
        assert (str(field.type), field.nullable) == (want, k >= required), field.name
    table = parquet.read()
    table.validate(full=True)
    assert table.num_rows == len(rows) > 0
    nulls = failed = 0
    for k, field in enumerate(schema):
        got = table.column(k).to_pylist()
        want = [r[k] for r in rows]
        if str(field.type) == "string":
            assert got == [w or None for w in want]
            failed += sum(g is not None for g in got)
            continue
        assert table.column(k).null_count == want.count("")
        for g, w in zip(got, want):
            if w == "":
                assert g is None, field.name
                nulls += 1
            elif field.name in integers:
                assert g == int(w), field.name
            else:
                assert bits(g) == bits(float(w)), (field.name, g, w)
    return nulls, failed


def test_a_sweep_with_failed_points(pq, tmp_path):
    data = ROOT / "tests" / "data" / "sweepfile"
    for f in ["sub.avl", "sub.run", "sub.dat"]:
        shutil.copy(data / f, tmp_path / f)
    rudder = '[[parameter]]\npath = "rudder"'
    text = (data / "sweep.toml").read_text()
    assert text.count(rudder) == 1
    # Mach 1.5 fails every state.
    mach = '[[parameter]]\npath = "Mach"\nvalues = [0, 1.5]\n\n'
    (tmp_path / "s.toml").write_text(text.replace(rudder, mach + rudder))
    out = volar(tmp_path, "sweep", "s.toml", "-q", "--no-summary", "--parquet", "s.parquet")
    header = out.splitlines()[0].split(",")
    parameters = text.count("[[parameter]]") + 1
    outputs = len(header) - parameters - 1
    assert outputs >= 3
    nulls, failed = check(pq, tmp_path / "s.parquet", out, parameters)
    assert (nulls, failed) == (6 * outputs, 6)


def test_a_grid(pq, tmp_path):
    for f in RUNS.iterdir():
        if f.name in ("b737.avl", "b737.run", "b737.mass") or f.suffix == ".dat":
            shutil.copy(f, tmp_path / f.name)
    # The states at Mach 1.2 fail.
    out = volar(
        tmp_path,
        "grid", "b737.avl", "-q", "--fast", "--vary=alpha=0:4:3", "--vary=mach=0:1.2:2",
        "--derivatives", "--printed-moments", "--parquet", "g.parquet",
        code=1,
    )  # fmt: skip
    header = out.splitlines()[0].split(",")
    first = header.index("CL")
    nulls, failed = check(pq, tmp_path / "g.parquet", out, first)
    assert (nulls, failed) == (3 * (len(header) - 1 - first), 3)


# test's side file leaves strips without a section polar: empty cells.
@pytest.mark.parametrize(
    "sample, source, empty", [("test", "test", 30), ("testcdcl-section", "section", 0)]
)
def test_strip_polars(pq, tmp_path, sample, source, empty):
    data = ROOT / "tests" / "data" / "polars"
    shutil.copy(RUNS / f"{sample}.avl", tmp_path)
    shutil.copy(RUNS / "sd7037.dat", tmp_path)
    for ext in ["run", "polars"]:
        shutil.copy(data / f"{source}.{ext}", tmp_path / f"{sample}.{ext}")
    for f in ["root.csv", "tip.csv"]:
        shutil.copy(data / f, tmp_path)
    out = volar(
        tmp_path,
        "polars", f"{sample}.avl", "-q", "--alpha", "0,4,8", "--parquet", "p.parquet",
    )  # fmt: skip
    nulls, failed = check(pq, tmp_path / "p.parquet", out, 1, integers=("strip",), error=False)
    assert (nulls, failed) == (empty, 0)


def test_the_check_can_fail(pq, tmp_path):
    """One unit in the last place, a null and a wrong name are caught."""
    pa = importlib.import_module("pyarrow")
    schema = pa.schema([pa.field("x", pa.float64(), nullable=False), ("y", pa.float64())])

    def write(x, y, names=("x", "y")):
        table = pa.table([[x], [y]], schema=schema).rename_columns(list(names))
        pq.write_table(table, tmp_path / "t.parquet")

    text = "x,y\n0.1,\n"
    write(0.1, None)
    assert check(pq, tmp_path / "t.parquet", text, 1, error=False) == (1, 0)
    for args in [
        (0.10000000000000002, None),
        (0.1, 0.0),
        (0.1, None, ("x", "z")),
    ]:
        write(*args)
        with pytest.raises(AssertionError):
            check(pq, tmp_path / "t.parquet", text, 1, error=False)
