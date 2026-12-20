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
- **NeuralFoil**, for an airfoil coordinate file at the Reynolds numbers and
  alphas given (needs `pip install neuralfoil`):

      python3 tools/polars/xfoil_to_csv.py --neuralfoil naca2412.dat --re 5e5,1e6 --alpha -4:8:2 > naca2412.csv

The sample run is in `tests/data/polars-xfoil/`: two XFOIL-format files and
the CSV the script wrote from them. The test
`crates/ravl-io/tests/polar_xfoil_csv.rs` checks that the CSV reads into the
same sets as the two files.

## Licences

The script only reads the tools' output; neither tool is copied into RAVL.

- XFOIL (Mark Drela, MIT): GPL-2 (GNU General Public License, version 2).
- NeuralFoil (Peter Sharpe): MIT licence.
