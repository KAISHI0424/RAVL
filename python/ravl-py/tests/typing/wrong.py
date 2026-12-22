"""T2262, T2263: wrong uses of the typed dicts of `ravl.modes`,
`ravl.sweep_summary` and `ravl.check_sweep` that `mypy --strict` must
reject (python.yml compares its errors with wrong.expected), so a stub
loosened to `object` or `Any` is caught; never run."""

import ravl

case = ravl.modes("plane.avl")  # setup, not wrong
damping: str = case["modes"][0]["damping_ratio"]
level: int = case["modes"][0]["level"]
mass: str = case["state"]["mass"]
every: int = ravl.modes("bd.avl", None)[0]["case"] + "1"
missing = case["modes"][0]["frequency"]
solved: str = ravl.sweep_summary("out.csv")["solved"]
status: int = ravl.check_sweep("sweep.toml")["status"]
count: int = ravl.check_sweep("sweep.toml")["points"]
