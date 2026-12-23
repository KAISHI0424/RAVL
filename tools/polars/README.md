# tools/polars

`xfoil_to_csv.py` writes a VOLAR polar CSV (`re,mach,alpha,cl,cd,cm`, the
format `volar_io::polar::read_polar_csv` reads) from airfoil analysis runs.
It stays outside the solver and is not run in CI; VOLAR itself never calls
XFOIL or NeuralFoil.

- **XFOIL polar files** (XFOIL's `PACC` output), one per Reynolds and Mach
  number:

      python3 tools/polars/xfoil_to_csv.py naca2412_re5e5.pol naca2412_re1e6.pol > naca2412.csv

  The numbers are copied as XFOIL printed them, so the CSV gives the same
  values as reading each `.pol` file with `volar_io::polar::read_xfoil_polar`.
  Files with CRLF line endings (XFOIL on Windows) work the same
  (`naca2412_re5e5_crlf.pol` in the sample).
- **NeuralFoil**, for an airfoil coordinate file at the Reynolds numbers and
  alphas given (needs `pip install neuralfoil`):

      python3 tools/polars/xfoil_to_csv.py --neuralfoil naca2412.dat --re 5e5,1e6 --alpha -4:8:2 > naca2412.csv

The sample run is in `tests/data/polars-xfoil/`: two XFOIL-format files and
the CSV the script wrote from them. The test
`crates/volar-io/tests/polar_xfoil_csv.rs` checks that the CSV reads into the
same sets as the two files.

## Which Reynolds numbers to run

Run XFOIL (or NeuralFoil) over the Reynolds numbers the strips see, so no
lookup clamps. `volar polars CASE.avl --polars SIDE --json` gives each
strip's `re` and, as `re_range`, the smallest and largest of them over
the strips with a polar; for test.avl with its run file (docs/polars.md's
walk-through) the strips that have a polar run from Re 872386 to
Re 2050270, so the sample's 500000 and 1000000 sets cover the low end only
and a third set at about 2.1e6 would cover the rest.
Without `--json`, a run in which any lookup clamps in Reynolds number
(`volar polars`, and `volar solve`, `derivs`, `hinge` or `shear` with
`--polars`) prints the same range on stderr after the clamp warning, as a note ending "re_range: Re LO
to Re HI over the strips with a polar".
`volar check --polars SIDE --solve` prints it on stdout per such run case,
before its summary line.

## Refused rows

VOLAR wants alpha to increase within each Reynolds and Mach number, so the
script checks the rows before it writes anything. Rows that `read_polar_csv`
would refuse, such as these (an XFOIL file whose last alpha goes back):

```csv
re,mach,alpha,cl,cd,cm
0.500e6,0.000,-2.000,0.0120,0.00890,-0.0540
0.500e6,0.000,2.000,0.4700,0.00840,-0.0570
0.500e6,0.000,1.000,0.3600,0.00830,-0.0560
```

make it write no CSV, exit with status 1 and print `read_polar_csv`'s own
message:

```text
xfoil_to_csv.py: line 4: alpha 1 does not increase from 2 (Re 500000, Mach 0); VOLAR would refuse the CSV
```

## XFOIL files cut short or damaged

The script reads an XFOIL file the way `volar_io::polar::read_xfoil_polar`
does and refuses one with the same message, after
`xfoil_to_csv.py: FILE: `, exit status 1 and no CSV. The sample files are
in `tests/data/polars-xfoil/edge/`. Blank lines between rows are skipped,
and the Reynolds number may be written as XFOIL does (`0.500 e 6`), as a
plain number (`500000`) or with an exponent (`0.50e6`); the CSV keeps its
text:

```text
header-only.pol: line 3: the polar table has no rows
short-row.pol: line 5: 6 numbers for 7 columns
stars.pol: line 5: Bot_Xtr is not a number: *******
no-mach.pol: the polar has no Mach number (no `Mach =` line)
no-reynolds.pol: the polar has no Reynolds number (no `Re =` on a Mach line)
blank-between.pol: 2 rows, Re 500000, Mach 0
re-plain.pol: 2 rows, Re 500000, Mach 0
re-exponent.pol: 2 rows, Re 500000, Mach 0
```

## One Reynolds number written two ways

Rows belong to a set by the value of their Reynolds and Mach numbers, not
by their text, so files that write the same Reynolds number differently
join into one set (the alphas of the joined rows must still increase):

```csv
re,mach,alpha,cl,cd,cm
0.500e6,0.000,-2.000,0.0120,0.00890,-0.0540
500000,0.000,2.000,0.4700,0.00840,-0.0570
0.50e6,0.000,4.000,0.6900,0.00900,-0.0580
```

reads as one set of three rows at Re 500000.

Two files of one Reynolds number whose alphas overlap are refused even
when the number is written differently: `naca2412_re5e5.pol` (`0.500 e 6`,
alphas -4 to 8) followed by a copy of it written `Re = 500000` gives
lines 2 to 8 of `naca2412.csv` and then, on line 9, alpha -4 again:

```text
xfoil_to_csv.py: line 9: alpha -4 does not increase from 8 (Re 500000, Mach 0); VOLAR would refuse the CSV
```

## NeuralFoil ranges

A `--re` or `--alpha` range is `from:to:step`. A step of 0, or one that goes
away from `to`, is refused before NeuralFoil runs, with exit status 1:

```text
xfoil_to_csv.py: --alpha 8:-4:2: the step must not be 0 and must go from the first value towards the second
```

A range that goes down (`8:-4:-2`) is allowed but gives decreasing alphas,
which the check above refuses; give alphas from low to high.

## Licences

The script only reads the tools' output; neither tool is copied into VOLAR.

- XFOIL (Mark Drela, MIT): GPL-2 (GNU General Public License, version 2).
- NeuralFoil (Peter Sharpe): MIT licence.
