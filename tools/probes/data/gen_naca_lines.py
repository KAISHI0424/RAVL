#!/usr/bin/env python3
"""Generate naca_lines.txt, the input of the naca_line probe (T176).

Usage: python3 tools/probes/data/gen_naca_lines.py > tools/probes/data/naca_lines.txt

Each significant line is one case: the line AVL reads as the designator
after a NACA keyword. Hand-written edge cases first (inline comments that
touch the number or stand after it, signs, decimals, exponents, commas,
nulls, '/', repeat counts, the limits of a 4-byte integer, tabs, text),
then pseudo-random lines (fixed seed) built from the same pieces. ASCII
only. No line is exactly "EOF", and no line holds only tabs and blanks:
AVL's READ stops the program on such a line ("End of file"), which would
end the probe (VOLAR's own test covers that case). The output is committed; this script
documents how it was made.
"""
import random

HAND = [
    "2412", "0012", "12", "0", "4412  ", "  2412", "2412 ! comment", "2412!x",
    "2412!", "2412 !", "  !2412", "2412.0", "2412.", "+2412", "-2412",
    "24,12", "24 12", "2412,", ",2412", ",", ",,", "2412 ,", "2*", "2*2412",
    "1*2412", "0*2412", "*2412", "/", "2412/", "2412 /", "/2412",
    "2147483647", "2147483648", "-2147483648", "-2147483649", "99999999999",
    "1e3", "1E3", "1d3", "0x10", "2412abc", "abc", "NACA", "SECTION", "T",
    "'2412'", '"2412"', "2412;", "2412 ;", "2412\t!c", "\t2412", "2412\t",
    "2412\t3", "0012 0.1 0.9", "2412 2413", "00000000000000000000002412",
    "+", "-", ".", "+-1", "1+", "--1", "2412!2413", "2412 ! 2413",
    "2412" + " " * 250, " " * 250 + "2412", "1" * 300,
]

PIECES = ["2", "4", "1", "0", "9", "+", "-", ".", "e", "!", ",", "/", "*",
          " ", " ", "x", "\t", ";", "'"]


def main():
    rng = random.Random(176)
    lines = list(HAND)
    while len(lines) < 260:
        n = rng.randint(1, 8)
        line = "".join(rng.choice(PIECES) for _ in range(n))
        if line.strip(" ") != "EOF" and line.strip(" \t"):
            lines.append(line)
    for line in lines:
        assert line.strip(" ") != "EOF" and line.strip(" \t")
        print(line)


main()
