"""T2262: wrong uses of `ravl.modes`'s typed dicts that `mypy --strict`
must reject (python.yml compares its errors with wrong.expected), so a
stub loosened to `object` or `Any` is caught; never run."""

import ravl

case = ravl.modes("plane.avl")
damping: str = case["modes"][0]["damping_ratio"]
level: int = case["modes"][0]["level"]
mass: str = case["state"]["mass"]
every: int = ravl.modes("bd.avl", None)[0]["case"] + "1"
missing = case["modes"][0]["frequency"]
