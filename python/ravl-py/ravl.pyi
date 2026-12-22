# Type stubs for the `ravl` module (T1779); names with a leading
# underscore are stub-only types (the dicts' shapes). maturin ships this file and a
# PEP 561 `py.typed` marker in the wheel. tests/test_ravl.py checks that
# every public name has a stub here and that every stub is public.

from os import PathLike
from pathlib import Path
from typing import Literal, Optional, Sequence, TypedDict, Union, overload

import numpy as np
import numpy.typing as npt

_Path = Union[str, PathLike[str]]
_Floats = npt.NDArray[np.float64]

OUTPUTS: list[str]
RUN_CASE_NAMES: list[str]
MODE_COLUMNS: list[str]
LEVELS: dict[int, str]
REQUIREMENTS: dict[str, str]

class _SweepColumnCounts(TypedDict, total=False):
    missing: int
    # sp_level only: rows at levels 1 (satisfactory), 2 (acceptable),
    # 3 (controllable) and 4 (worse than Level 3).
    level_counts: list[int]

class _SweepColumnRange(_SweepColumnCounts):
    name: str
    least: Optional[tuple[float, int]]
    greatest: Optional[tuple[float, int]]

class _SweepSummary(TypedDict):
    solved: int
    failed: int
    failed_rows: list[int]
    columns: list[_SweepColumnRange]

class _SweepPoints(TypedDict):
    parameters: list[str]
    points: _Floats
    model: Path
    mass: Optional[Path]
    run: Optional[Path]
    geometries: Optional[int]
    design_sets: Optional[int]
    mach_warnings: list[_MachWarning]

class _CheckError(TypedDict):
    line: Optional[int]
    message: str

class _MachWarning(TypedDict):
    point: int
    message: str

class _CheckSweep(TypedDict):
    file: str
    status: Literal["ok", "error"]
    points: Optional[int]
    error: Optional[_CheckError]
    mach_warnings: list[_MachWarning]

class _Arrays(TypedDict):
    le: _Floats
    chord: _Floats
    area: _Floats
    c_cl: _Floats
    ai: _Floats
    cl_norm: _Floats
    cl: _Floats
    cd: _Floats
    cdv: _Floats
    cm_c4: _Floats
    cm_LE: _Floats
    xcp: _Floats
    surface: npt.NDArray[np.int64]
    dcp: _Floats
    outputs: dict[str, float]

class Model:
    """A configuration loaded by `ravl.load`."""

    @property
    def title(self) -> str: ...
    @property
    def controls(self) -> list[str]: ...
    @property
    def n_cases(self) -> int: ...
    def prepare(
        self,
        case: int = 1,
        *,
        mach: Optional[float] = None,
        xyz_ref: Optional[Sequence[float]] = None,
        cdref: Optional[float] = None,
    ) -> Prepared: ...

class Prepared:
    """A setup about one Mach number and reference point, made by `Model.prepare`."""

    @property
    def mach(self) -> float: ...
    @property
    def xyz_ref(self) -> list[float]: ...
    @property
    def cdref(self) -> float: ...
    def evaluate(
        self,
        alpha: float = 0.0,
        beta: float = 0.0,
        wrot: Sequence[float] = ...,
        delcon: Optional[Sequence[float]] = None,
        *,
        fast: bool = False,
    ) -> dict[str, float]: ...
    def evaluate_arrays(
        self,
        alpha: float = 0.0,
        beta: float = 0.0,
        wrot: Sequence[float] = ...,
        delcon: Optional[Sequence[float]] = None,
        *,
        fast: bool = False,
    ) -> _Arrays: ...
    def evaluate_batch(
        self, states: Sequence[dict[str, object]], *, fast: bool = False
    ) -> list[dict[str, float]]: ...

def load(path: _Path) -> Model: ...
def sweep_csv(
    path: _Path, *, fast: Optional[bool] = None, points: Optional[Sequence[Sequence[float]]] = None
) -> str: ...
def rerun_failed(path: _Path, csv: _Path, *, fast: Optional[bool] = None) -> str: ...
def failed_parameters(path: _Path, csv: Optional[_Path] = None) -> str: ...
@overload
def sweep(
    path: _Path, *, fast: Optional[bool] = None, summary: Literal[False] = False
) -> dict[str, object]: ...
@overload
def sweep(
    path: _Path, *, fast: Optional[bool] = None, summary: Literal[True]
) -> tuple[dict[str, object], _SweepSummary]: ...
def sweep_points(path: _Path) -> _SweepPoints: ...
def check_sweep(path: _Path) -> _CheckSweep: ...
@overload
def modes(
    path: _Path,
    case: int = 1,
    *,
    levels: Optional[str] = None,
    mass_sensitivities: bool = False,
    conditions: bool = False,
    eispack: bool = False,
) -> dict[str, object]: ...
@overload
def modes(
    path: _Path,
    case: Optional[Sequence[int]],
    *,
    levels: Optional[str] = None,
    mass_sensitivities: bool = False,
    conditions: bool = False,
    eispack: bool = False,
) -> list[dict[str, object]]: ...
@overload
def sweep_summary(path: _Path) -> _SweepSummary: ...
@overload
def sweep_summary(*, text: str) -> _SweepSummary: ...
