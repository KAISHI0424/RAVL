#!/usr/bin/env python3
"""The table by crate of a test coverage summary, for the coverage job's page.

    tools/coverage_by_crate.py coverage-summary.txt

reads what `cargo llvm-cov report --summary-only` prints and writes a Markdown
table: the lines and functions of each crate and how many the tests ran, the
least covered crate first, then the total. A summary without files, with a line
it can't read, or whose files don't add up to its own total is refused.
"""

import sys


def read(text):
    """Lines and functions, (all, missed) each, by crate, and the total's."""
    crates, total = {}, None
    for number, line in enumerate(text.splitlines(), 1):
        cells = line.split()
        if not cells or cells[0] == "Filename" or set(line.strip()) == {"-"}:
            continue
        # Name; regions, missed, cover; functions, ...; lines, ...; branches, ...
        try:
            if len(cells) != 13:
                raise ValueError
            row = [int(cells[k]) for k in (7, 8, 4, 5)]
            if not (0 <= row[1] <= row[0] and 0 <= row[3] <= row[2]):
                raise ValueError
        except ValueError:
            sys.exit(f"line {number} is not a file's row: {line.strip()}")
        if total:
            sys.exit(f"line {number} comes after the total")
        if cells[0] == "TOTAL":
            total = row
            continue
        crate = cells[0].replace("\\", "/").split("/")[0]
        crates[crate] = [a + b for a, b in zip(crates.get(crate, [0] * 4), row)]
    if not crates or not total:
        sys.exit("no coverage summary: a file's row and the total are needed")
    added = [sum(column) for column in zip(*crates.values())]
    if added != total:
        sys.exit(f"the files add up to {added}, the total says {total}")
    return crates, total


def share(count, missed):
    """The part that ran; rounded down, so that 100.00% leaves nothing out."""
    if count == 0:
        return "-"
    return f"{10000 * (count - missed) // count / 100:.2f}%"


def table(text):
    crates, total = read(text)
    ran = lambda row: 1.0 if row[0] == 0 else 1 - row[1] / row[0]
    rows = sorted(crates.items(), key=lambda item: (ran(item[1]), item[0]))
    out = [
        "| Crate | Lines | Not run | Run | Functions | Not run | Run |",
        "|-------|------:|--------:|----:|----------:|--------:|----:|",
    ]
    for name, (lines, no_line, functions, no_function) in [*rows, ("**All**", total)]:
        out.append(
            f"| {name} | {lines} | {no_line} | {share(lines, no_line)} "
            f"| {functions} | {no_function} | {share(functions, no_function)} |"
        )
    return "\n".join(out)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.strip())
    with open(sys.argv[1], encoding="utf-8") as summary:
        print(table(summary.read()))
