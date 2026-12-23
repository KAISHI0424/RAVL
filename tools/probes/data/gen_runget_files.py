#!/usr/bin/env python3
"""Generate runget_files.txt, the input of the RUNGET probe (T181, T182).

Usage: python3 tools/probes/data/gen_runget_files.py > tools/probes/data/runget_files.txt

Sections, one per .run file the probe reads with AVL's own RUNGET:

    === <name> | <control names>
    <the file's lines>

A name starting with '@' is a sample file in reference/avl-3.52/runs/ (no
lines follow); the control names are that sample's CONTROL names in .avl
order (AVL's DNAME list). Other sections are scenario files written out by
the probe. Scenario values are distinct integers (the line number times
1000 plus a counter) so a test can see which slot each line set. ASCII only.
"""

SAMPLES = {
    "b737": "slat flap aileron elevator rudder",
    "bd": "elevator rudder",
    "bd2": "elevator rudder",
    "bdc": "elevator rudder",
    "circle": "",
    "greff": "flap1 flap2 flap3",
    "plane": "aileron elevator rudder",
    "square": "",
    "supergee": "camber aileron elevator rudder",
    "supra": "flap aileron elevator rudder",
    "supra0": "flap aileron elevator rudder",
    "suprad": "flap aileron elevator rudder",
    "test": "flap aileron elevator rudder",
    "ttest": "flap aileron elevator rudder",
    "vanilla": "flap aileron elevator rudder",
    "w": "",
}

PARAMS = ["alpha", "beta", "pb/2V", "qc/2V", "rb/2V", "CL", "CDo", "bank",
          "elevation", "heading", "Mach", "velocity", "density", "grav.acc.",
          "turn_rad.", "load_fac.", "X_cg", "Y_cg", "Z_cg", "mass", "Ixx",
          "Iyy", "Izz", "Ixy", "Iyz", "Izx", "visc CL_a", "visc CL_u",
          "visc CM_a", "visc CM_u"]
VARS = ["alpha", "beta", "pb/2V", "qc/2V", "rb/2V"]
CONS = ["alpha", "beta", "pb/2V", "qc/2V", "rb/2V", "CL", "CY",
        "Cl roll mom", "Cm pitchmom", "Cn yaw  mom"]


class Counter:
    def __init__(self):
        self.k = 0

    def __call__(self):
        self.k += 1
        return str(self.k)


def section(name, controls, lines):
    out = [f"=== {name} | {controls}"]
    out.extend(lines)
    return out


def main():
    out = []
    for s, controls in SAMPLES.items():
        out.append(f"=== @{s}.run | {controls}")

    v = Counter()
    # n01: every exact name, as RUNSAV writes them (padded, one case).
    lines = [" Run case  1:  exact names", ""]
    for var in VARS + ["flap", "aileron"]:
        for con in CONS + ["flap", "aileron"]:
            lines.append(f" {var:<12} ->  {con:<12}= {v()}")
    lines.append("")
    for p in PARAMS:
        lines.append(f" {p:<9} = {v()}   unit")
    out += section("n01_exact", "flap aileron", lines)

    # n02: prefixes, substrings, case, blanks, tabs, cuts.
    names = ["a", "al", "lpha", "alph", "b", "/2V", "2V", "pb", "q", "r",
             "Alpha", "ALPHA", "", " ", "\talpha", "alpha\t", "al pha",
             "alpha_long_name", "alphaalphaalph", "fl", "ap", "aileronXX",
             "verylongcontr", "verylongcontrol1", "e", "x"]
    cons = ["C", "c", "CL", "Cl", "Cm", "Cn", "mom", "roll", "yaw", "yaw  mom",
            "yaw mom", "pitchmom", "Cl roll mom", "Cl roll mom!", "CY", "Y",
            "", "\tCL", "/2V", "flap", "verylongcontr", "verylongcontrol",
            "a", "e", "unknown"]
    lines = [" Run case  2:  name matching"]
    for n in names:
        lines.append(f" {n} -> CL = {v()}")
    for c in cons:
        lines.append(f" alpha -> {c} = {v()}")
    for n, c in [("bogus", "bogus"), ("bogus", "CL"), ("alpha", "bogus"),
                 ("", ""), ("beta", "")]:
        lines.append(f"{n}->{c}={v()}")
    out += section("n02_partial", "flap elevator verylongcontrol1", lines)

    # n03: parameter names: exact, cut to 8 characters, prefixes, case.
    pnames = PARAMS + ["visc CL", "visc CM", "visc", "elevatio", "elev",
                       "grav", "X", "Y", "Z", "cg", "I", "Ix", "Iz", "a",
                       "mach", "MACH", "Mac", "density_extra", "",
                       " ", "\tMach", "bogus", "load", "turn", "CD", "CDo ",
                       "  velocity  ", "e", "V"]
    lines = [" Run case  3:  parameter names"]
    for p in pnames:
        lines.append(f" {p} = {v()}")
    for p in pnames[:12]:
        lines.append(f"{p}={v()}")
    out += section("n03_params", "flap", lines)

    # n04: duplicated control names and names equal to fixed ones.
    lines = [" Run case  4:  control names"]
    for n in ["beta", "betaflap", "flap", "flap2", "flap22", "CL", "D1", "d1"]:
        lines.append(f" {n} -> {n} = {v()}")
        lines.append(f" {n} -> CL = {v()}")
    out += section("n04_controls", "betaflap flap2 flap22 CLflap", lines)

    # n05: several cases, names in each; unknown names between.
    lines = []
    for ir in (1, 3, 2):
        lines.append(f" Run case {ir:2d}:  case {ir}")
        lines.append(f" alpha -> CL = {v()}")
        lines.append(f" nothing -> CL = {v()}")
        lines.append(f" beta -> nothing = {v()}")
        lines.append(f" nothing = {v()}")
        lines.append(f" Mach = {v()}")
    out += section("n05_cases", "flap", lines)

    # v01: number forms on constraint and parameter lines (list-directed).
    forms = ["0.5", ".5", "-.5e-3", "+1", "1d3", "1D-2", "1e+2", "1.5 m/s",
             "1,2", "1 2", ",", "/", "2*5", "3*", "  7  ", "1.0e0\t", "\t3",
             "0", "-0", "1e-310", "1e308", "1.", "-1.e1", "1.0/", "5,"]
    lines = [" Run case  1:  number forms"]
    for k, f in enumerate(forms):
        p = PARAMS[k % 26]
        lines.append(f" {p} = {f}")
    for k, f in enumerate(forms[:10]):
        lines.append(f" {VARS[k % 5]} -> {CONS[k]} = {f}")
    out += section("v01_numbers", "", lines)

    # Errors end the file: AVL prints the line and sets NRUN = 0.
    errors = [
        ("e01_con_value", [" Run case  1:  a", " alpha -> CL = abc", " Mach = 1"]),
        ("e02_par_value", [" Run case  1:  a", " Mach = 0.1", " Run case  2: b",
                           " beta = 1.2.3", " Mach = 2"]),
        ("e03_index", [" Run case  1:  a", " Mach = 0.1", " Run case  2: b",
                       " Mach = 0.2", " Run case x1: c", " Mach = 3"]),
        ("e04_overflow", [" Run case  1:  a", " Mach = 1e400"]),
        ("e05_nan", [" Run case  1:  a", " Mach = nan", " CL = 2"]),
        ("e06_inf", [" Run case  1:  a", " Mach = inf", " CL = 2"]),
        ("e07_letter", [" Run case  1:  a", " Mach = T"]),
        ("e08_long", [" Run case  1:  a", "     " + "Mach = " + "9" * 30 + "x" + " " * 40 + "ignored"]),
        ("e09_after_unknown", [" Run case  1:  a", " bogus = 1", " Mach = bad", " CL = 1"]),
        ("e10_unknown_name_bad_value", [" Run case  1:  a", " bogus = bad", " Mach = 0.5"]),
        # A blank value or index: AVL stops with a runtime error (no FILE row).
        ("c01_blank_con_value", [" Run case  1:  a", " alpha -> CL =", " Mach = 1"]),
        ("c02_blank_par_value", [" Run case  1:  a", " Mach =    "]),
        ("c03_blank_index", [" Run case   :  a", " Mach = 1"]),
        ("e11_after_crash_case", [" Run case  1:  still read", " Mach = 0.25"]),
    ]
    for name, lines in errors:
        out += section(name, "", lines)

    # NRMAX = 25 (T256): 25 cases, 26 cases, 26 in the middle, large and
    # negative indices; lines after a bad index are ignored until the next
    # header.
    def cases(indices):
        lines = []
        for ir in indices:
            lines.append(f" Run case{ir:3d}:  case {ir}")
            lines.append(f" alpha -> CL = {ir}.5")
            lines.append(f" Mach = 0.{ir:02d}")
        return lines
    out += section("l01_25_cases", "flap", cases(range(1, 26)))
    out += section("l02_26_cases", "flap", cases(range(1, 27)))
    out += section("l03_26_between", "flap", cases([1, 26, 2, 27, 25]))
    out += section("l04_big_and_negative", "", cases([3, 100, 999, -1, -99, 0, 4]))
    out += section("l05_26_only", "", cases([26]))

    # T621: lines RUNGET skips or cuts without a message. Value lines before
    # the first header and after an out-of-range one, text past column 80
    # (a value cut short, an `=` past it, a long title), and the printed
    # unknown names and NRMAX index, each of which VOLAR warns about with a
    # line number.
    out += section("w01_silent", "flap", [
        " alpha -> CL = 1.25",
        " Mach = 0.5",
        " ---------------------------------------------",
        " Run case  1:  w01 " + "t" * 50 + "x" * 30,
        " Mach = 0.1",
        " Mach = 0." + "1" * 69 + "999",
        " " * 79 + " Mach = 7",
        " bogus = 2",
        " alpha -> bogus = 3",
        " nothing -> CL = 4",
        " Run case 26:  past NRMAX",
        " alpha -> CL = 26.5",
        " Mach = 0.26",
        " ",
        " Run case  2:  w01b",
        " flap -> flap = 0.75" + " " * 70,
        " Run case  0:  zero",
        " CL = 3",
        " Run case 99:  big",
        " CL = 4",
    ])

    # T766: NaN and infinite values in each kind of line: a constraint
    # value, a deflection, the parameters EXEC takes (Mach, CG, CDo), in
    # the spellings gfortran reads (any case, a sign, Infinity).
    out += section("t01_nan_values", "flap", [
        " Run case  1:  nan and inf",
        " alpha -> CL = NaN",
        " beta -> beta = -Inf",
        " flap -> flap = nan",
        " Mach = Inf",
        " X_cg = NAN",
        " Y_cg = -NaN",
        " Z_cg = +Infinity",
        " CDo = -inf",
        " Run case  2:  infinite targets",
        " alpha -> alpha = Infinity",
        " pb/2V -> Cl roll mom = -INFINITY",
        " flap -> Cm pitchmom = +inf",
        " velocity = nan",
    ])

    for line in out:
        print(line)


main()
