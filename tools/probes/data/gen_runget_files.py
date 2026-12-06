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

    for line in out:
        print(line)


main()
