#!/usr/bin/env python3
"""Generate coord_files.txt, the input of the READBL probe (T165).

Usage: python3 tools/probes/data/gen_coord_files.py > tools/probes/data/coord_files.txt

Many small airfoil coordinate files, each starting with a line "@@@@ FILE":
hand-written edge cases first (name lines, domain lines, Lednicer counts,
pairs split over lines, blank lines, nulls, slashes, repeat counts, bad
values, 999 end markers, clockwise order, too many points), then
pseudo-random files (fixed seed). The first coordinate pair of every file is
two plain numbers on one line, because a null there would leave AVL's
variables undefined. The output is committed; this script documents how it
was made.
"""
import math
import sys
import random

E = "\u00e9"


def foil(n=9, cw=False, fmt="{:.6f} {:.6f}"):
    pts = []
    for i in range(n):
        t = 2 * math.pi * i / (n - 1)
        x = 0.5 + 0.5 * math.cos(t)
        y = 0.06 * math.sin(t) * (1 if not cw else -1)
        pts.append(fmt.format(x, y))
    return pts


HAND = [
    ["NACA TEST"] + foil(),
    foil(),
    ["CLOCKWISE"] + foil(cw=True),
    ["NAME", "-1 2 -1 1"] + foil(),
    ["NAME", "-1 2 -1 1 5"] + foil(),
    ["NAME", "1 2 3"] + foil(),
    ["NAME", "abc"] + foil(),
    ["NAME", "1 2 x 4"] + foil(),
    ["NAME"],
    ["NAME", ""],
    [""],
    ["   "],
    ["1.0 0.0"],
    ["1.0 0.0", "0.5"],
    ["NAME", "1.0 0.0", "0.5", "0.1", "0.0 0.0", "0.5 -0.1", "1.0 0.0"],
    ["NAME", "1.0 0.0", "", "   ", "0.5 0.1 7 8 junk", "0 0", "0.5 -0.1", "1 0"],
    ["NAME", "1.0 0.0", "0.5,0.1", "0.0 , 0.0", "0.5 ,-0.1", "1,0"],
    ["NAME", "1.0 0.0", "0.5 /", "0.0 0.0", "/", "1 0"],
    ["NAME", "1.0 0.0", ",0.2", "0.0,", "0.5,,", "1 0"],
    ["NAME", "1.0 0.0", "0.5,", ",0.3", "0 0"],
    ["NAME", "1.0 0.0", "0.5,", "", "0.3", "0 0"],
    ["NAME", "1.0 0.0", "2*0.5", "3*0.25", "0 0"],
    ["NAME", "1.0 0.0", "0.5", ";", "0 0"],
    ["NAME", "1.0 0.0", "0.5 ;", "0 0"],
    ["NAME", "1.0 0.0", "0.5 x", "0 0"],
    ["NAME", "1.0 0.0", "x 0.5", "0 0"],
    ["NAME", "1.0 0.0", "0.5 0.1", "999.0 999.0"],
    ["NAME", "1.0 0.0", "0.5 0.1", "999 0", "1 0"],
    ["NAME", "1.0 0.0", "0.5 0.1", "999 0", "999 0"],
    ["NAME", "1.0 0.0", "0.5 0.1", "999 0", "999 0", "1 2"],
    ["NAME", "1.0 0.0", "0.5 0.1", "999.0"],
    ["NAME", "1.0 0.0", "999.0 1", "0 0"],
    ["NACA 4412 LEDNICER", "3. 3.", "", "0 0", "0.5 0.1", "1 0", "", "0 0", "0.5 -0.1", "1 0"],
    ["NAME\twith tab"] + foil(),
    ["\t1.0 0.0"] + foil(),
    ["1.0 0.0 1e3"] + foil(),
    ["1.0D0 0.0E0"] + foil(),
    ["1.0 0.0 x"] + foil(),
    ["N" * 100] + foil(),
    [" " * 85 + "N"] + foil(),
    ["NAME", "1.0 0.0", "1.5+3 2", "inf 0", "nan 1", "1e400 0", "0 0"],
    ["NAME", "1.0 0.0", "0.5 0.1   ! comment", "0 0"],
    ["NAME", "1.0 0.0", "0.5 0.1", "1 0"] + ["0.5 0.0"] * 296,
    ["NAME", "1.0 0.0", "0.5 0.1", "1 0"] + ["0.5 0.0"] * 297,
    ["NAME", "1.0 0.0", "0.5 0.1", "1 0"] + ["0.5 0.0"] * 400,
    ["NAME", "1 0", "0 0"],
    ["NAME", "1 0", "0 0", "1 0"],
    ["NAME", "1.0 0.0", "0.5 0.1\r", "0 0\r"],
    # T288: UTF-8 names and domain lines, where AVL's 80-byte LINE counts
    # bytes: 50 two-byte characters (40 kept), a cut inside a 2-byte and a
    # 4-byte character, exactly 80 bytes, blanks before a split character,
    # numbers before a split character (a name to AVL), and domain lines
    # with a character split at byte 80 as their 4th or 5th field.
    [E * 50] + foil(),
    ["a" + E * 40] + foil(),
    ["abc" + "\U0001F600" * 20] + foil(),
    ["\u20ac" * 26 + "ab"] + foil(),
    ["x" + " " * 78 + E + "z"] + foil(),
    ["1 0" + " " * 76 + E] + foil(),
    ["1 0" + " " * 77 + E, "0 0", "1 0.1"],
    ["Profil " + E, "-1 2 -1 1 ! " + E * 50] + foil(),
    ["Profil " + E, "0 1 2" + " " * 74 + E] + foil(),
    ["Profil " + E, "0 1 2 3" + " " * 72 + E] + foil(),
]

TOKS = ["0.5", "-0.25", "1", "0", ".5", "1e-3", "2D-2", "1.5+0", "x", "2*0.1", ",", "/",
        ";", "999", "999.0"]
SEPS = [" ", "  ", ",", ", ", "\t", "\n", "\n\n", " ,\n"]


def random_file(rng):
    lines = []
    if rng.random() < 0.7:
        lines.append(rng.choice(["AIRFOIL", "NACA 0012", "my foil 2", "x"]))
        if rng.random() < 0.2:
            lines.append(rng.choice(["-1 2 -1 1", "1 2", "0 1 2 3 4"]))
    lines.append("{:.4f} {:.4f}".format(rng.random(), rng.random() - 0.5))
    body = ""
    for _ in range(rng.randint(0, 30)):
        if rng.random() < 0.8:
            body += "{:.4f}".format(rng.random() - 0.2)
        else:
            body += rng.choice(TOKS)
        body += rng.choice(SEPS)
    lines += body.split("\n")
    return lines


def main():
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    rng = random.Random(165)
    files = HAND + [random_file(rng) for _ in range(120)]
    for f in files:
        print("@@@@ FILE")
        for ln in f:
            assert "\n" not in ln and not ln.startswith("@@@@")
            print(ln)


main()
