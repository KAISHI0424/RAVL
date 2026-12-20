#!/usr/bin/env python3
"""Write a RAVL polar CSV (re,mach,alpha,cl,cd,cm) from XFOIL or NeuralFoil.

Kept outside the solver and not run in CI (T1033, plan P8). RAVL reads
XFOIL polar files directly too (a side-file line may name them); this
script is for joining several runs into one table, or for NeuralFoil,
which has no file format of its own.

XFOIL polar files (PACC output), one per Reynolds/Mach number:

    python3 tools/polars/xfoil_to_csv.py naca2412_re5e5.pol naca2412_re1e6.pol > naca2412.csv

NeuralFoil (pip install neuralfoil; MIT licence), for an airfoil
coordinate file at the Reynolds numbers and alphas given:

    python3 tools/polars/xfoil_to_csv.py --neuralfoil naca2412.dat --re 5e5,1e6 --alpha -4:8:2 > naca2412.csv

Each file's Reynolds and Mach number come from its `Mach = ... Re = ...`
line; rows keep XFOIL's alpha order (RAVL wants alphas increasing within
a Reynolds and Mach number, and the script refuses rows that would break
that, with read_polar_csv's message). The numbers are copied as XFOIL
printed them.
"""

import sys


def reynolds_after(line):
    """XFOIL's `Re =     1.000 e 6`: mantissa, then `e` and the exponent."""
    words = line[line.index("Re =") + 4 :].split()
    if len(words) >= 3 and words[1] in ("e", "E"):
        return words[0] + "e" + words[2]
    return words[0]


def mach_after(line):
    return line[line.index("Mach =") + 6 :].split()[0]


def xfoil_rows(path):
    """(re, mach, alpha, cl, cd, cm) text fields of one XFOIL polar file."""
    re = mach = None
    columns = None
    rows = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            if "Re =" in line and "Mach =" in line:
                re, mach = reynolds_after(line), mach_after(line)
            words = line.split()
            if not words:
                continue
            if words[0].lower() == "alpha":
                columns = [w.lower() for w in words]
                continue
            if columns is None or set(words[0]) <= set("-"):
                continue
            field = dict(zip(columns, words))
            rows.append((re, mach, field["alpha"], field["cl"], field["cd"], field["cm"]))
    if re is None or columns is None:
        raise SystemExit(f"{path}: not an XFOIL polar file (no Mach/Re line or no alpha header)")
    return rows


def rust_number(text):
    """A number as Rust's `{}` prints an f64 (RAVL's error messages)."""
    from decimal import Decimal

    out = format(Decimal(repr(float(text))), "f")
    return out[:-2] if out.endswith(".0") else out


def refusal(rows):
    """The error `read_polar_csv` would give for these rows, or None.

    Alphas must increase within each Reynolds and Mach number. Line 1 is
    the header, so row k (from 0) is line k + 2.
    """
    last = {}
    for k, (re, mach, alpha, *_rest) in enumerate(rows):
        key = (float(re), float(mach))
        a = float(alpha)
        if key in last and a <= last[key]:
            return (
                f"line {k + 2}: alpha {rust_number(alpha)} does not increase from "
                f"{rust_number(last[key])} (Re {rust_number(re)}, Mach {rust_number(mach)})"
            )
        last[key] = a
    return None


def float_text(x):
    return repr(float(x))


def neuralfoil_rows(dat, res, alphas):
    import neuralfoil as nf  # imported only here: an optional dependency

    rows = []
    for re in res:
        for a in alphas:
            out = nf.get_aero_from_dat_file(dat, alpha=a, Re=re)
            rows.append(
                (float_text(re), "0", float_text(a), float_text(out["CL"]),
                 float_text(out["CD"]), float_text(out["CM"]))
            )
    return rows


RANGE_ERROR = "xfoil_to_csv.py: {option} {text}: the step must not be 0 and must go from the first value towards the second"


def ranged(text, option):
    """`-4:8:2` (from, to, step) or a comma list."""
    if ":" in text:
        lo, hi, step = (float(v) for v in text.split(":"))
        if step == 0 or (hi - lo) / step < 0:
            raise SystemExit(RANGE_ERROR.format(option=option, text=text))
        n = int(round((hi - lo) / step)) + 1
        return [lo + k * step for k in range(n)]
    return [float(v) for v in text.split(",")]


def main(argv):
    args = argv[1:]
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return 0 if args else 2
    if args[0] == "--neuralfoil":
        opts = dict(zip(args[2::2], args[3::2]))
        rows = neuralfoil_rows(
            args[1], ranged(opts["--re"], "--re"), ranged(opts["--alpha"], "--alpha")
        )
    else:
        rows = [r for path in args for r in xfoil_rows(path)]
    error = refusal(rows)  # also a NeuralFoil --alpha range that goes down
    if error is not None:
        print(f"xfoil_to_csv.py: {error}; RAVL would refuse the CSV", file=sys.stderr)
        return 1
    print("re,mach,alpha,cl,cd,cm")
    for r in rows:
        print(",".join(r))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
