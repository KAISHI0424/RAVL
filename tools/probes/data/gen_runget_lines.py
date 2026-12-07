#!/usr/bin/env python3
"""Generate runget_lines.txt, the input of the RUNGET line-class probe (T180).

Usage: python3 tools/probes/data/gen_runget_lines.py > tools/probes/data/runget_lines.txt

Part 1: hand-written lines: text before the first run case, case headers
with titles (long, blank, tabbed), constraint and parameter lines with the
'->', '=' and ':' marks in every order and at columns 1, 79, 80 and past 80
(AVL reads an 80-character LINE), and headers whose index is out of range.
Part 2: every 3-character index field over a small alphabet in front of a
':' (blanks, separators, repeat counts, signs, digits, letters, tabs), each
followed by a constraint line, so the probe shows which case each header
selects (a null field keeps the previous case). Headers keep ':' past
column 3 (AVL reads outside LINE otherwise).
Part 3: pseudo-random lines (fixed seed) from the same pieces.
ASCII only: AVL counts bytes. The output is committed; this script documents
how it was made.
"""
import itertools
import random

HAND = [
    "text before any run case",
    " alpha -> CL = 0.5",
    " CL = 0.5",
    "",
    " ---------------------------------------------",
    " Run case  1:   -unnamed-",
    "",
    " alpha        ->  CL          =   1.16647",
    " beta         ->  beta        =   0.00000",
    " Cl roll mom ->  Cl roll mom =   0.00000",
    " alpha     =   8.24035",
    " pb/2V     = -0.645134E-24",
    " grav.acc. =   10.0000",
    " velocity  =   30.8633     m/s",
    " a = 1 = 2",
    " a -> b -> c = 1",
    " = alone",
    "=1",
    "->=1",
    "->",
    " -> no equals",
    " - > split arrow = 1",
    " alpha >- CL = 1",
    " a = 1 -> after equals",
    " CL = 1 -> b",
    "x" * 77 + "->=",
    "x" * 78 + "->",
    "x" * 79 + "=",
    "x" * 80 + "= past column 80",
    "x" * 79 + "-> past column 80 = 1",
    " alpha -> CL " + " " * 60 + "= 1",
    " alpha -> CL " + " " * 70 + "= 1",
    " name\t=\t1",
    "\talpha\t->\tCL\t=\t1",
    " Run case  2: second case title",
    " Run case  2: same index again",
    " Run case 25: last allowed",
    " Run case 26: one too many",
    " alpha -> alpha = 1 (ignored, no valid case)",
    " Run case  0: zero",
    " beta -> beta = 0",
    " Run case -1: negative",
    " Run case999: big",
    " Run case  3:",
    " Run case  4:" + " " * 70,
    " Run case  5:   " + "T" * 50,
    " Run case  6: " + "t" * 39 + "!",
    " Run case  7:\ttab title\t",
    " Run case  8:  title: with colon",
    " Run case  9: title -> with = marks",
    "x" * 76 + "10:title cut at 80 columns",
    "x" * 77 + "11:",
    "x" * 80 + " 1: colon past column 80",
    " alpha -> CL = 1 : colon makes this a header",
    " Run case 12: twelve",
    "",
    "   ",
    "\t",
    "! comment",
    "# comment",
    " Run case 1 : blank before colon",
    " Run case,1 : comma",
    " Run case+12: plus",
    "Run 1:",
    "123: no blank before",
    "abc12: letters before",
]

ALPHABET = [" ", ",", "/", "*", "+", "-", "0", "1", "2", "5", "9", ".", "a", "e", "\t", ";"]

def main():
    out = list(HAND)
    for k, combo in enumerate(itertools.product(ALPHABET, repeat=3)):
        field = "".join(combo)
        out.append(f"Case{field}: f{k}")
        out.append(f" v{k} -> c{k} = {k}")
    rng = random.Random(180)
    pieces = [" ", "  ", "\t", "->", "-", ">", "=", ":", "1", "12", "25", "26",
              "0", "-3", ",", "/", "2*", "alpha", "CL", "Run case", "x" * 30]
    for _ in range(600):
        n = rng.randint(1, 9)
        line = "".join(rng.choice(pieces) for _ in range(n))
        if ":" in line[:3]:
            line = "x  " + line  # keep ':' past column 3
        out.append(line)
    for line in out:
        print(line)

main()
