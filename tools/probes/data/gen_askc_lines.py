#!/usr/bin/env python3
"""Generate askc_lines.txt, the input lines of the ASKC probe (T926).

Usage: python3 tools/probes/data/gen_askc_lines.py > tools/probes/data/askc_lines.txt

Hand-written edge cases first, then pseudo-random ASCII lines (fixed seed)
built from letters of both cases, digits, the characters ASKC stops at
(blank, '-', '+', '.', ','), other punctuation and tabs, with leading
blanks and lengths up to past 128 characters. The output is committed;
this script documents how it was made.
"""
import random

HAND = [
    "",
    " ",
    "m",
    "M",
    "mode",
    "modes",
    "oper x",
    "v 70",
    "v70",
    "v-3",
    "v+3",
    "v.5",
    "v,5",
    "   v   70   ",
    "2",
    "2,3",
    "-",
    "+",
    ".",
    ",",
    "-1",
    "ixx 2",
    "ixxixx 2",
    "abcdefgh",
    "ab cd ef",
    "x\t1",
    "\tx 1",
    "?",
    "!",
    "n new name",
    "n",
    "a" * 130,
    "b " + "1234567890" * 13,
    "c" + " " * 20 + "7" * 90,
    " " * 100 + "z 1",
    " " * 127 + "q",
    "d" + " " * 70 + "1 2 3 4 5 6 7 8 9 10 11 12 13 14 15",
    "e " + "x" * 79 + "yz",
    "f " + "x" * 80,
    "g " + " " * 79 + "late",
    "{[]}",
    "a_b 1",
    "x=1",
    "Q",
    "zz",
    "sc",
    "SC",
]

random.seed(926)
PIECES = list("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ") + list("0123456789") \
    + [" ", " ", " ", "-", "+", ".", ",", "\t", "!", "/", "*", "=", "_", "?"]
lines = list(HAND)
for _ in range(300):
    n = random.choice([0, 1, 2, 3, 4, 5, 6, 8, 10, 20, 40, 79, 80, 81, 100, 127, 128, 129, 140])
    lead = " " * random.choice([0, 0, 0, 1, 3, 10])
    lines.append(lead + "".join(random.choice(PIECES) for _ in range(n)))
for line in lines:
    print(line)
