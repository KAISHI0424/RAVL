#!/usr/bin/env python3
"""Plot `ravl response --json` or `ravl locus --json` output with matplotlib.

Not run in CI. Usage:

    ravl response plane.avl --control elevator --step 1 --json -q > r.json
    python3 tools/plot/plot_json.py r.json theta q

    ravl locus plane.avl --speed 20:40:21 --json -q > l.json
    python3 tools/plot/plot_json.py l.json

A response file plots the named columns (default: every state) against
`t`. A locus file (it has a `parameter`) plots each mode's eigenvalues
(`re1`/`im1`, `re2`/`im2`, ...) in the complex plane; missing values
(null, the table's `-`) are skipped.
"""

import json
import sys

import matplotlib.pyplot as plt


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    with open(argv[1], encoding="utf-8") as f:
        v = json.load(f)
    columns = v["columns"]
    series = v["series"]
    if "parameter" in v:
        modes = (len(columns) - 1) // 2
        for k in range(1, modes + 1):
            pairs = [
                (re, im)
                for re, im in zip(series[f"re{k}"], series[f"im{k}"])
                if re is not None and im is not None
            ]
            plt.plot([p[0] for p in pairs], [p[1] for p in pairs], ".-", label=f"mode {k}")
        plt.xlabel("real")
        plt.ylabel("imaginary")
        plt.title(f"root locus over {v['parameter']}")
    else:
        names = argv[2:] or columns[1:]
        for name in names:
            plt.plot(series["t"], series[name], label=name)
        plt.xlabel("t")
        plt.title(f"{v['file']} run case {v['case']}")
    plt.legend()
    plt.grid(True)
    plt.show()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
