#!/usr/bin/env python3
"""Generate getflt_lines.txt, the input lines of the GETFLT probe (T134).

Usage: python3 tools/probes/data/gen_getflt_lines.py > tools/probes/data/getflt_lines.txt

Hand-written edge cases first, then pseudo-random lines (fixed seed) built from
numbers in every Fortran form, bad tokens and every separator GETFLT and the
list-directed READ behind it treat specially (blank, tab, comma, slash, '!',
';', repeat counts like 2*7). The output is committed; this script documents
how it was made.
"""
import random

HAND = [
    "",
    "   ",
    "1 2 3",
    "1,2,3",
    "1,,2",
    ",1",
    ",,",
    "1,",
    "1, ",
    "1 ,2",
    "1 , 2",
    "1 2 / 3",
    "/",
    "1/2",
    "1\t2",
    "\t1 2",
    "1 2\t3 4",
    "!1 2",
    "1 2 ! 3",
    "1!2",
    "2*7 1",
    "3* 1",
    "2*",
    "1;2",
    "1 ; 2",
    "abc",
    "1 abc",
    "1.2.3 4",
    "1.0d-3 2.5E+2 .5 5. +4 -0",
    "1.5+3 2-1",
    "inf -Infinity NaN",
    " ".join(["1.25"] * 30),
    " ".join(["12345.678"] * 13) + " 9.87654321",
    " " * 120 + "1 2 3",
    " " * 126 + "45 6",
    "1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20",
    "1q2 5",
    "0*5",
    "infx",
    " " * 126 + "123",
    " " * 127 + "7",
    "1,,3 / 4",
    # Header-style lines: IYSYM IZSYM ZSYM read as INTEGER, INTEGER, REAL.
    "1 0 0.0",
    "-1 1 -0.5",
    "+1 -0 2",
    "0 0 0",
    "1 1.0 0",
    "1. 0 0",
    "1e0 0 0",
    "2147483647 -2147483648 1",
    "2147483648 0 0",
    "2*1 0.5",
    "1 2*0",
    "1,,0.5",
    "1 0 /",
    "1 0",
    "0 0 0.0 ! ground",
    "3 -7 1.5d0",
]

GOOD = ["1", "-2.5", "3e2", "1.0D-3", ".5", "5.", "+4", "0", "-0", "1.5E+300",
        "2.5e-310", "7", "12345678901234567890", "1.5+3", "2*7", "3*", "1*-1.5",
        "inf", "-Infinity", "NaN", "1d0", "0.1", "-1e-5", "6.02E23"]
BAD = ["abc", "1.2.3", "e5", "+", "-", ".", "1e", "x7", "*", "2**3", "1..2",
       "--1", "1e+", "1,5e"]
SEPS = [" ", " ", " ", "  ", ",", ",", ", ", " , ", ",,", "\t", " / ", "/",
        " ! ", ";", " ; "]


def line(rng):
    toks = [rng.choice(GOOD) for _ in range(rng.randint(1, 8))]
    if rng.random() < 0.3:
        toks[rng.randrange(len(toks))] = rng.choice(BAD)
    out = rng.choice(["", "", "", " ", ","])
    for k, t in enumerate(toks):
        if k:
            out += rng.choice(SEPS)
        out += t
    return out + rng.choice(["", "", "", " ", ",", " /"])


# Where gfortran accepts a ';' as a null value and where it stops with an
# error (T157): appended after the random lines so earlier line numbers stay.
SEMICOLONS = [";", " ;", "; 1", ";1", "1 ;", "1 ; 2", "1 ;2", "1; 2", ",;",
              ", ;", "1,;2", "1 ;;2", "1 ; ; 2", " ; 1", "1 2 ;", "1 , ; 2",
              ";;", "x ;", "2*7 ; 1", "1 ; , 2", "1 ;/", "3* ; 1", "1\t;\t2"]


def main():
    rng = random.Random(1734)
    lines = HAND + [line(rng) for _ in range(330)] + SEMICOLONS
    for ln in lines:
        assert "\n" not in ln and len(ln) <= 200
        print(ln)


if __name__ == "__main__":
    main()
