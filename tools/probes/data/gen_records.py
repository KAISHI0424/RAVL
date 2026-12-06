#!/usr/bin/env python3
"""Generate records.txt, the input of the records probe (T174).

Usage: python3 tools/probes/data/gen_records.py > tools/probes/data/records.txt

A text file whose lines end in every way a file from another system can:
LF (Unix), CR LF (Windows), a lone CR (old Mac, or a stray CR), and
mixtures such as CR CR LF and LF CR. Hand-written lines first, then
pseudo-random lines (fixed seed). The last line has no line end. The bytes
are written as they are (the file is marked -text in .gitattributes so
that git never converts its line ends). The output is committed; this
script documents how it was made.
"""
import random
import sys

TERMINATORS = ["\n", "\r\n", "\r", "\r\r\n", "\n\r", "\r\n\r\n", "\n\n", "\r\r"]
PIECES = ["abc", "SURFACE", "1.0 2.0", " ", "  ", "\t", "!", "#", "x", "0012",
          "\x0c", "Wing", "my foil.dat", ","]


def main():
    rng = random.Random(174)
    out = []
    hand = [
        ("Plane Vanilla", "\r\n"),
        ("0.0", "\r\n"),
        ("", "\r\n"),
        ("mid", "\r"),
        ("dle", "\n"),
        ("trailing blanks   ", "\r\n"),
        ("tab\t", "\r"),
        ("", "\r"),
        ("cr cr lf", "\r\r\n"),
        ("lf cr", "\n\r"),
        ("x" * 300, "\r\n"),
        ("y" * 255 + "\r" + "z", "\n"),
    ]
    for text, end in hand:
        out.append(text + end)
    for _ in range(300):
        text = "".join(rng.choice(PIECES) for _ in range(rng.randint(0, 5)))
        out.append(text + rng.choice(TERMINATORS))
    out.append("last line, no line end")
    sys.stdout.buffer.write("".join(out).encode("ascii"))


main()
