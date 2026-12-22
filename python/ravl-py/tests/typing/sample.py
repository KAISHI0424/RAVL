"""T1779: a script using the whole API, checked with `mypy --strict`
against ravl.pyi (python.yml); never run."""

import pathlib
from typing import Optional

import ravl


def main(folder: pathlib.Path) -> None:
    model = ravl.load(folder / "plane.avl")
    names: list[str] = model.controls
    print(model.title, model.n_cases, names, ravl.OUTPUTS)
    prepared = model.prepare(1, mach=0.3, xyz_ref=[0.0, 0.0, 0.0], cdref=0.01)
    print(prepared.mach, prepared.xyz_ref, prepared.cdref)
    outputs: dict[str, float] = prepared.evaluate(0.1, 0.0, [0.0, 0.0, 0.0], [1.0], fast=True)
    arrays = prepared.evaluate_arrays(alpha=0.1)
    batch: list[dict[str, float]] = prepared.evaluate_batch([{"alpha": 0.1}], fast=False)
    rows: int = arrays["le"].shape[0]
    first: float = float(arrays["chord"][0])
    print(outputs["CL"], rows, first, arrays["outputs"]["CL"], batch[0]["CD"])
    sweep_file = folder / "sweep.toml"
    text: str = ravl.sweep_csv(sweep_file, fast=None)
    some: str = ravl.sweep_csv(sweep_file, points=[[0.0, 1.0]])
    done: str = ravl.rerun_failed(sweep_file, folder / "out.csv", fast=False)
    tables: str = ravl.failed_parameters(sweep_file, folder / "out.csv")
    print(len(some), len(done))
    columns = ravl.sweep(sweep_file)
    pair = ravl.sweep(sweep_file, summary=True)
    points = ravl.sweep_points(sweep_file)
    print(columns["CL"], pair[1]["failed_rows"], points["points"].shape, points["model"].name)
    summary = ravl.sweep_summary(folder / "out.csv")
    again = ravl.sweep_summary(text=text)
    for c in summary["columns"]:
        least = c["least"]
        if least is not None:
            value: float = least[0]
            row: int = least[1]
            print(c["name"], value, row)
    print(again["solved"] + again["failed"])
    # T2260: ravl.modes's typed dicts.
    case = ravl.modes(folder / "plane.avl", 1, levels="A,I", mass_sensitivities=True)
    alpha: float = case["state"]["alpha"]
    for mode in case["modes"]:
        zeta: float = mode["damping_ratio"]
        half: Optional[float] = mode["time_to_half"]
        level = mode.get("level")
        if level is not None and level != "worse":
            print(mode["name"], zeta, half, level)
        sens = mode.get("mass_sensitivities")
        if sens is not None:
            print(sens["ixx"]["re"], mode["vector"][0]["state"])
    every = ravl.modes(folder / "bd.avl", None)
    listed = ravl.modes(folder / "bd.avl", [1, 2])
    print(alpha, len(every), listed[0]["case"], every[0]["eigenvalues"][0]["im"])
