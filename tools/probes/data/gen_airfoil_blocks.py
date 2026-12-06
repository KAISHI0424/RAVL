#!/usr/bin/env python3
"""Generate airfoil_blocks.txt, the input of the airfoil probe (T173).

Usage: python3 tools/probes/data/gen_airfoil_blocks.py > tools/probes/data/airfoil_blocks.txt

Each block starts with a line "@@@@ BLOCK" and holds the lines that follow
an AIRFOIL keyword in a .avl file. Hand-written edge cases first (comment,
blank and tab lines between points, inline comments, commas, nulls, a '/',
one-number lines, text, keywords, Fortran exponents, the end of the file
right after the points, a runtime-error line, and blocks with 298 to 301
points around AVL's IBX = 300 limit), then pseudo-random blocks (fixed
seed). ASCII only. The output is committed; this script documents how it
was made.
"""
import random

NUMS = ["0", "1", "1.0", "0.5", "-0.25", "+0.125", ".5", "5.", "1e-3", "1E+2",
        "1d0", "-1.5D-1", "0.0000001", "123456789", "3.14159265358979"]

HAND = [
    ["1 0", "0.5 0.06", "0 0", "0.5 -0.04", "1 0", "SECTION"],
    ["1.0 0.0", "0.0 0.0", "1.0 0.0"],
    [],
    ["SECTION"],
    ["1 0", "! comment", "# comment", "", "   ", "0 0", "NACA"],
    ["1 0", "\t", "0 0", "NACA"],
    ["1 0 ! trailing comment", "0 0!x", "  0.5   0.1   ", "CLAF"],
    ["1,0", "0.5,0.05", "0 , 0", "1,   0", "CDCL"],
    ["1 0", "0.5", "0 0"],
    ["1 0", "0.5 abc", "0 0"],
    ["1 0", "abc 0.5", "0 0"],
    ["1 0 2", "0 0 3 4", "1 2,3", "SECTION"],
    ["1 0", "0.5,,", "0 0"],
    ["1 0", ",0.2", "0 0"],
    ["1 0", "0.3,", "0 0"],
    ["1 0", "0.4 /", "0 0"],
    ["1 0", "2*0.7", "0 0"],
    ["1 0", "2*", "0 0"],
    [",,", "1 0"],
    ["1 / 2", "0 0"],
    ["1 0", "1d0 2D-1", "1q0 1", "0 0"],
    ["1 0", "1.e5 -.5e-5", "0 0"],
    ["1 0", "1 ,", "0 0"],
    ["1 0", "1\t2", "0 0"],
    ["1 0", "1\t 2", "0 0"],
    ["1 0", " 2 3", "SURFACE"],
    ["1 0", "1 0", "1 0", "1 0"],
    ["1 0", "!", "#", "0 0"],
    ["1 0", "  ! 2 3", "0 0"],
    ["1 0", "0 0", "BODY"],
    ["1 0", "0 0", "1 0", "SURF"],
    ["1 0", "T F", "0 0"],
    ["1 0", "INF 0", "0 0"],
    ["1 0", "x" * 130 + " 1 2", "0 0"],
    ["1 0", " " * 126 + "1 2", "0 0"],
    ["1 0", " " * 127 + "1 2", "0 0"],
    ["1 0", "1" + " " * 126 + "2", "0 0"],
    ["1 0", "1" + " " * 127 + "2", "0 0"],
    ["1 0", "+", "0 0"],
    ["1 0", "-", "0 0"],
    ["1 0", ".", "0 0"],
    ["1 0", "1 2 ;", "0 0"],
]


def points(n):
    return ["%.6f %.6f" % (1 - i / max(n - 1, 1), 0.01 * (i % 7)) for i in range(n)]


def random_block(rng):
    lines = []
    for _ in range(rng.randint(0, 8)):
        r = rng.random()
        if r < 0.55:
            sep = rng.choice([" ", "  ", ",", ", ", "\t ", " ,"])
            line = rng.choice(NUMS) + sep + rng.choice(NUMS)
            if sep == " ," and rng.random() < 0.5:
                line = rng.choice(NUMS) + " , " + rng.choice(NUMS)
        elif r < 0.65:
            line = rng.choice(["! c", "# c", "", "  "])
        elif r < 0.75:
            line = rng.choice(NUMS) + rng.choice(["", " ! 9", ","])
        elif r < 0.85:
            line = rng.choice(NUMS) + " " + rng.choice(NUMS) + " " + rng.choice(NUMS)
        else:
            line = rng.choice(["SECTION", "NACA", "abc", "1 x", "x 1", "CONTROL"])
        if rng.random() < 0.15:
            line = " " * rng.randint(1, 3) + line
        lines.append(line)
    if rng.random() < 0.7:
        lines.append(rng.choice(["SECTION", "NACA", "CLAF", "BODY"]))
    return lines


def main():
    rng = random.Random(173)
    blocks = list(HAND)
    blocks += [points(n) + ["SECTION"] for n in (298, 299, 300, 301)]
    blocks += [points(299)]
    blocks += [random_block(rng) for _ in range(160)]
    for b in blocks:
        print("@@@@ BLOCK")
        for line in b:
            assert not line.startswith("@@@@")
            print(line)


main()
