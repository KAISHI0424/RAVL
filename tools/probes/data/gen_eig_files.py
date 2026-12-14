#!/usr/bin/env python3
"""Generate eig_files.txt, the scenario files of the EIGINP probe (T850).

Usage: python3 tools/probes/data/gen_eig_files.py > tools/probes/data/eig_files.txt

First the reference samples' eig.txt files (by "@" path, read from the
run folder), then hand-written edge cases. Most edge cases start with the
three header lines AVL's EIGOUT writes (HEADER below); the others give
their lines in full. The output is committed; this script documents how
it was made.
"""

SAMPLES = ['plane', 'b737', 'supra', 'bd', 'bd2', 'bdc', 'supergee', 'supra0', 'suprad']

HEADER = ['# t', '# ', '#   Run case     Eigenvalue']

# (name, starts with HEADER, lines after it)
SCENARIOS = [
    ('empty', False, []),
    ('one-line', False, ['# t']),
    ('two-lines', False, ['# t', '# ']),
    ('header-only', True, []),
    ('one-value', True, ['       1   -0.25          2.0']),
    ('out-of-range', True, [' 0 1 2', ' 26 3 4', ' -1 5 6', ' 25 7 8', ' 1 9 10']),
    ('thirteen', True, [' 2 1.5 -1', ' 2 2.5 -2', ' 2 3.5 -3', ' 2 4.5 -4', ' 2 5.5 -5', ' 2 6.5 -6', ' 2 7.5 -7', ' 2 8.5 -8', ' 2 9.5 -9', ' 2 10.5 -10', ' 2 11.5 -11', ' 2 12.5 -12', ' 2 13.5 -13']),
    ('split-pair', True, [' 3 -0.5', ' 2.0', ' 3', ' 4.0 5.0']),
    ('blank-lines', True, ['', ' 1 1 2', '', '', ' 1 3 4', '']),
    ('letters', True, [' 1 1 2', ' 1 abc 4', ' 1 5 6']),
    ('real-run-case', True, [' 1 1 2', ' 1.0 3 4']),
    ('commas', True, ['1,2,3', '2 , 4 , 5']),
    ('slash', True, [' 4 1.5 2.5', ' 4 7 /', ' 4 /']),
    ('nulls', True, [' 5 1 2', ' 5,,3', ' ,6,']),
    ('repeat', True, [' 6 2*1.5', ' 2*6 9']),
    ('partial-at-end', True, [' 7 1 2', ' 7 3']),
    ('tabs', True, ['\t8\t1.25\t-3.5']),
    ('exponents', True, [' 9 1.0E-03 -2.5D+02', ' 9 .5e1 -0.']),
    ('header-letters', False, ['run case data', 'more words 1 2 3', '3 4 5', ' 10 1 2']),
    ('trailing-text', True, [' 11 1 2 extra words', ' 11 3 4']),
    ('semicolon', True, [' 12;1;2']),
    ('plus-signs', True, [' +13 +1.5 +2']),
    ('big-run-case', True, [' 99999999999 1 2', ' 14 1 2']),
    ('nan-inf', True, [' 15 NaN Infinity', ' 15 -Inf 1']),
]


def main():
    for s in SAMPLES:
        print(f"=== @../../outputs/{s}/eig.txt")
    for name, header, lines in SCENARIOS:
        print(f"=== {name}")
        for line in (HEADER if header else []) + lines:
            print(line)


if __name__ == "__main__":
    main()
