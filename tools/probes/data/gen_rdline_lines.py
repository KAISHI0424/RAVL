#!/usr/bin/env python3
"""Generate rdline_lines.txt, the input of the RDLINE probe (T160).

Usage: python3 tools/probes/data/gen_rdline_lines.py > tools/probes/data/rdline_lines.txt

Hand-written edge cases first (comment lines, blank and tab-only lines,
leading blanks and tabs, '!' and '#' in every position, trailing blanks,
lines longer than AVL's 256-character LINE), then pseudo-random lines
(fixed seed) built from the same pieces. ASCII only: AVL counts bytes.
The output is committed; this script documents how it was made.
"""
import random

HAND = [
    "Plane Vanilla",
    "",
    " ",
    "   ",
    "\t",
    " \t ",
    "\t\t",
    "! comment",
    "# comment",
    "!",
    "#",
    "  ! indented bang",
    "  # indented hash",
    "\t! tab then bang",
    "\t# tab then hash",
    "SURFACE ! inline comment",
    "SURFACE! no blank",
    "SURFACE  ",
    "SURFACE  \t",
    "SURFACE\t\t! tab comment",
    "  SURFACE   ",
    "\tSURFACE",
    " \tSURFACE",
    "\t SURFACE",
    "Wing   ! name with blanks before the comment",
    "1 2 3 ! 4 5",
    "1 2 3 !! 4",
    "a!b!c",
    "  !a!b",
    "!a!b",
    " x!",
    " x !",
    "x" * 255 + "!",
    "x" * 256 + "!",
    "x" * 300,
    " " * 255 + "y",
    " " * 256 + "y",
    " " * 300 + "y",
    "y" + " " * 254 + "z",
    "y" + " " * 255 + "z",
    " " * 10 + "!" + " " * 10,
    "0.0 0.0 0.0 ! x y z",
    "NACA 0012 0.1 0.9",
    "AFILE \"my file.dat\" ! quoted",
    "COMPONENT",
    "#!both",
    "!#both",
    "   \t   ",
]

PIECES = ["SURFACE", "Wing", "1.0", "-2", "0.5 0.5", "!", "! c", "#", "\t", " ",
          "  ", "NACA", "x!y", "\t!", "! \t", "AFILE", "1,2", "/", "=", "BODY"]


def line(rng):
    out = rng.choice(["", "", " ", "  ", "\t", " \t", "!", "#"])
    for _ in range(rng.randint(0, 6)):
        out += rng.choice(PIECES)
        if rng.random() < 0.6:
            out += rng.choice([" ", "  ", "\t"])
    if rng.random() < 0.05:
        out += " " * rng.randint(200, 300) + "tail"
    return out


def main():
    rng = random.Random(160)
    lines = HAND + [line(rng) for _ in range(330)]
    for ln in lines:
        assert "\n" not in ln and "\r" not in ln and ln.isascii()
        print(ln)


main()
