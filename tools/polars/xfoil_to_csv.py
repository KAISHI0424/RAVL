#!/usr/bin/env python3
"""Write a VOLAR polar CSV (re,mach,alpha,cl,cd,cm) from XFOIL or NeuralFoil.

Kept outside the solver and not run in CI (T1033, plan P8). VOLAR reads
XFOIL polar files directly too (a side-file line may name them); this
script is for joining several runs into one table, or for NeuralFoil,
which has no file format of its own.

XFOIL polar files (PACC output), one per Reynolds/Mach number:

    python3 tools/polars/xfoil_to_csv.py naca2412_re5e5.pol naca2412_re1e6.pol > naca2412.csv

NeuralFoil (pip install neuralfoil; MIT licence), for an airfoil
coordinate file at the Reynolds numbers and alphas given:

    python3 tools/polars/xfoil_to_csv.py --neuralfoil naca2412.dat --re 5e5,1e6 --alpha -4:8:2 > naca2412.csv

Each file's Reynolds and Mach number come from its `Mach = ... Re = ...`
line; rows keep XFOIL's alpha order (VOLAR wants alphas increasing within
a Reynolds and Mach number, and the script refuses rows that would break
that, with read_polar_csv's message). The numbers are copied as XFOIL
printed them.
"""

import re
import sys


def reynolds_after(line):
    """XFOIL's `Re =     1.000 e 6`: mantissa, then `e` and the exponent."""
    words = line[line.index("Re =") + 4 :].split()
    if not words:
        return None
    if len(words) >= 3 and words[1] in ("e", "E"):
        return words[0] + "e" + words[2]
    return words[0]


NUMBER = re.compile(r"[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?")


def skipped(line):
    t = line.strip()
    return not t or t.startswith("#")


def xfoil_rows(path):
    """(re, mach, alpha, cl, cd, cm) text fields of one XFOIL polar file.

    Refuses a file with the message `volar_io::polar::read_xfoil_polar`
    gives for it (line numbers from 1), and one without a Mach or
    Reynolds number with `XfoilPolar::to_set`'s.
    """
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()

    def refuse(message):
        raise SystemExit(f"xfoil_to_csv.py: {path}: {message}")

    re_text = mach = None
    header = None
    for i, line in enumerate(lines):
        if skipped(line):
            continue
        if "Mach =" in line:
            mach = line[line.index("Mach =") + 6 :].split()[:1]
            mach = mach[0] if mach and NUMBER.fullmatch(mach[0]) else None
            re_text = reynolds_after(line) if "Re =" in line else None
        words = line.split()
        if words and words[0].lower() == "alpha":
            header = i
            break
    if header is None:
        refuse("no polar table: no line starts with the column name alpha")
    columns = lines[header].split()
    lower = [c.lower() for c in columns]
    for name in ("alpha", "CL", "CD", "CM"):
        if name.lower() not in lower:
            refuse(f"line {header + 1}: the column line has no {name} column")
    rows = []
    previous = None
    for i in range(header + 1, len(lines)):
        line = lines[i]
        if skipped(line):
            continue
        t = line.strip()
        if not rows and set(t) <= set("- \t"):
            continue
        fields = t.split()
        if len(fields) != len(columns):
            refuse(f"line {i + 1}: {len(fields)} numbers for {len(columns)} columns")
        for field, column in zip(fields, columns):
            if not NUMBER.fullmatch(field):
                refuse(f"line {i + 1}: {column} is not a number: {field}")
        field = dict(zip(lower, fields))
        alpha = float(field["alpha"])
        if previous is not None and alpha <= previous:
            refuse(
                f"line {i + 1}: alpha {rust_number(field['alpha'])} does not increase "
                f"from {rust_number(previous)} on the row before"
            )
        previous = alpha
        rows.append((field["alpha"], field["cl"], field["cd"], field["cm"]))
    if not rows:
        refuse(f"line {header + 1}: the polar table has no rows")
    if mach is None:
        refuse("the polar has no Mach number (no `Mach =` line)")
    if re_text is None or not NUMBER.fullmatch(re_text):
        refuse("the polar has no Reynolds number (no `Re =` on a Mach line)")
    return [(re_text, mach, *r) for r in rows]


def rust_number(text):
    """A number as Rust's `{}` prints an f64 (VOLAR's error messages)."""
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
        print(f"xfoil_to_csv.py: {error}; VOLAR would refuse the CSV", file=sys.stderr)
        return 1
    print("re,mach,alpha,cl,cd,cm")
    for r in rows:
        print(",".join(r))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
