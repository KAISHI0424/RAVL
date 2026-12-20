# tools/polars

`xfoil_to_csv.py` writes a RAVL polar CSV (`re,mach,alpha,cl,cd,cm`, the
format `ravl_io::polar::read_polar_csv` reads) from airfoil analysis runs.
It stays outside the solver and is not run in CI; RAVL itself never calls
XFOIL or NeuralFoil.

- **XFOIL polar files** (XFOIL's `PACC` output), one per Reynolds and Mach
  number:

      python3 tools/polars/xfoil_to_csv.py naca2412_re5e5.pol naca2412_re1e6.pol > naca2412.csv

  The numbers are copied as XFOIL printed them, so the CSV gives the same
  values as reading each `.pol` file with `ravl_io::polar::read_xfoil_polar`.
  Files with CRLF line endings (XFOIL on Windows) work the same
  (`naca2412_re5e5_crlf.pol` in the sample).
- **NeuralFoil**, for an airfoil coordinate file at the Reynolds numbers and
  alphas given (needs `pip install neuralfoil`):

      python3 tools/polars/xfoil_to_csv.py --neuralfoil naca2412.dat --re 5e5,1e6 --alpha -4:8:2 > naca2412.csv

The sample run is in `tests/data/polars-xfoil/`: two XFOIL-format files and
the CSV the script wrote from them. The test
`crates/ravl-io/tests/polar_xfoil_csv.rs` checks that the CSV reads into the
same sets as the two files.

## Refused rows

RAVL wants alpha to increase within each Reynolds and Mach number, so the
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
xfoil_to_csv.py: line 4: alpha 1 does not increase from 2 (Re 500000, Mach 0); RAVL would refuse the CSV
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

The script only reads the tools' output; neither tool is copied into RAVL.

- XFOIL (Mark Drela, MIT): GPL-2 (GNU General Public License, version 2).
- NeuralFoil (Peter Sharpe): MIT licence.
