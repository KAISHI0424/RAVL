#!/usr/bin/env python3
"""Generate mass_unit_lines.txt, the input lines of the mass_units probe (T157).

Usage: python3 tools/probes/data/gen_mass_unit_lines.py > tools/probes/data/mass_unit_lines.txt

Every line is a "Lunit = value unit" parameter line of a .mass file, as AVL's
MASGET reads it. Hand-written edge cases first, then pseudo-random lines
(fixed seed) built from numbers in every Fortran form, null values, repeat
counts, slashes, tabs, bad words, long unit names and long lines. The output
is committed; this script documents how it was made.
"""
import random

HAND = [
    "Lunit = 0.0254 m",
    "Lunit = 0.3048 ft",
    "Lunit=2.5",
    "Lunit =     3 in",
    "Lunit = 2,7 in",
    "Lunit = 3*0.5 in",
    "Lunit = 4/junk in",
    "Lunit = 1.5+3 mm",
    "Lunit = 2.0D-1 dm",
    "Lunit = 7 ! a comment",
    "Lunit =\t6 m",
    "Lunit = 6\tm  cm",
    "Lunit = , ft",
    "Lunit = / ft",
    "Lunit = 2* ft",
    "Lunit = 0* ft",
    "Lunit = ",
    "Lunit =",
    "Lunit =\t m",
    "Lunit = \t",
    "Lunit = 9.81m/s2",
    "Lunit = abc",
    "Lunit = 1..2",
    "Lunit = 1e",
    "Lunit = -0 m",
    "Lunit = +.5 m",
    "Lunit = inf m",
    "Lunit = -Infinity m",
    "Lunit = nan m",
    "Lunit = 1;2 m",
    "Lunit = ;",
    "Lunit = 1,",
    "Lunit = ,1",
    "Lunit = 1e400 m",
    "Lunit = 1e-400 m",
    "Lunit = 1 abcdefghijklmnopqrstuvwxyz0123456789",
    "Lunit = 1 " + " " * 31 + "s",
    "Lunit = 1 " + " " * 32 + "s",
    "Lunit =" + " " * 246 + "12345",
    "Lunit =" + " " * 249 + "1",
    "Lunit =" + " " * 260 + "1",
    "my Lunit=2 in",
    "Lunit == 3 m",
    "Lunit = 3 = 4",
    "Lunit = 'm' 3",
    "Lunit = 1 2 3",
    "Lunit = 1.0 ft\r",
]

NUMBERS = ["1", "0", "-2", "+3", "0.5", ".25", "-.75", "1.", "2.5e3", "2.5E-3",
           "1d2", "1D-2", "1.5+3", "1.5-3", "3*2", "2*", "inf", "nan", "7Q1",
           "1e+300", "123456789012345678901234567890"]
BAD = ["x", "1x", "e5", "--1", "1.2.3", "1e", "T", "abc", "1+", ".", "+", "q"]
UNITS = ["", "m", "ft", "kg / m^3", "Lunit/Tunit^2", "! note", "a" * 40, "x y z"]
SEPS = [" ", "  ", ",", ", ", "\t", "/", " / ", ";"]


def word(rng):
    r = rng.random()
    if r < 0.6:
        return rng.choice(NUMBERS)
    if r < 0.75:
        return rng.choice(BAD)
    return rng.choice(NUMBERS) + rng.choice(SEPS) + rng.choice(NUMBERS + BAD)


def main():
    rng = random.Random(157)
    lines = list(HAND)
    while len(lines) < 400:
        lead = rng.choice(["", " ", "   ", "\t"])
        unit = rng.choice(UNITS)
        line = "Lunit =" + lead + word(rng) + (" " + unit if unit or rng.random() < 0.5 else "")
        lines.append(line)
    for line in lines:
        print(line)


main()
