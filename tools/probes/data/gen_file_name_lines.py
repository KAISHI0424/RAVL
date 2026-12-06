#!/usr/bin/env python3
"""Generate file_name_lines.txt, the input of the file_name probe (T172).

Usage: python3 tools/probes/data/gen_file_name_lines.py > tools/probes/data/file_name_lines.txt

Each significant line is one case: the line AVL reads as the file name after
an AFILE or BFILE keyword. Hand-written edge cases first (quoted, unquoted,
blanks and tabs inside and around the name, empty and unclosed quotes, text
before and after the quotes, '!' comments before, inside and after the
quotes, a quote past column 256), then pseudo-random lines (fixed seed)
built from the same pieces. ASCII only: AVL counts bytes. No line is exactly
"EOF", which the probe would mistake for the end of the file. The output is
committed; this script documents how it was made.
"""
import random

HAND = [
    "sd7037.dat",
    "  sd7037.dat  ",
    "my foil.dat",
    "my  foil.dat   ",
    '"my foil.dat"',
    '  "my foil.dat"  ',
    '" my foil.dat "',
    '"  padded  "',
    '"a"',
    '""',
    '"',
    '"open.dat',
    '  "open.dat   ',
    'pre"fix.dat"post',
    'before "quoted.dat" after',
    '"one" "two"',
    '"""',
    '""x"',
    '"a""b"',
    '"   "',
    '" "',
    '"\t"',
    '"\tfoil.dat\t"',
    '\tfoil.dat',
    'foil.dat\t',
    '\t"foil.dat"',
    '"foil.dat"\t',
    'foil.dat ! comment',
    'foil.dat! comment',
    'foil.dat   !',
    '"my foil.dat" ! comment',
    '"my ! foil.dat"',
    '"my foil.dat ! comment',
    '! comment line',
    '# comment line',
    '  ! indented bang',
    '  !"quoted.dat"',
    '!"quoted.dat"',
    '  # indented hash',
    '#"quoted.dat"',
    '',
    '   ',
    '\t',
    'C:\\airfoils\\naca 0012.dat',
    '"C:\\airfoils\\naca 0012.dat"',
    '../airfoils/e387.dat',
    "'single quoted.dat'",
    'x' * 255,
    'x' * 256,
    'x' * 300,
    '"' + 'x' * 253 + '"',
    '"' + 'x' * 254 + '"',
    '"' + 'x' * 300 + '"',
    ' ' * 250 + '"ab"',
    ' ' * 253 + '"ab"',
    'x' * 254 + '"y"',
    'x' * 250 + ' ! comment',
    '"' + ' ' * 100 + 'name' + ' ' * 100 + '"',
]

PIECES = [
    "foil", "e387.dat", "my", "naca", "0012", ".dat", "/", "\\", "-", "_",
    " ", "  ", "\t", '"', '"', '"', "!", "#", "'", "1", "x",
]


def random_line(rng):
    n = rng.randint(1, 10)
    line = "".join(rng.choice(PIECES) for _ in range(n))
    if rng.random() < 0.2:
        line = " " * rng.randint(1, 4) + line
    if rng.random() < 0.1:
        line = line + " " * rng.randint(1, 4)
    return line


def main():
    rng = random.Random(172)
    lines = list(HAND)
    while len(lines) < 400:
        line = random_line(rng)
        if line.strip(" ") != "EOF":
            lines.append(line)
    for line in lines:
        assert line.strip(" ") != "EOF"
        print(line)


main()
