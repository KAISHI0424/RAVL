"""T2262, T2263: wrong uses of the typed dicts of `volar.modes`,
`volar.sweep_summary` and `volar.check_sweep` that `mypy --strict` must
reject (python.yml compares its errors with wrong.expected), so a stub
loosened to `object` or `Any` is caught; never run."""

import volar

case = volar.modes("plane.avl")  # setup, not wrong
damping: str = case["modes"][0]["damping_ratio"]
level: int = case["modes"][0]["level"]
mass: str = case["state"]["mass"]
every: int = volar.modes("bd.avl", None)[0]["case"] + "1"
missing = case["modes"][0]["frequency"]
solved: str = volar.sweep_summary("out.csv")["solved"]
status: int = volar.check_sweep("sweep.toml")["status"]
count: int = volar.check_sweep("sweep.toml")["points"]
