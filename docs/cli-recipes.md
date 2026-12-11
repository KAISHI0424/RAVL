# `ravl` recipes

Worked examples of common jobs with the `ravl` command line. Every command
on this page runs on AVL's sample files (`reference/avl-3.52/runs`); a test
(`crates/ravl-cli/tests/cli_recipes.rs`) runs each block in order in a copy
of that folder and checks the output shown. Run `ravl <command> --help` for
every option, and see [cli.md](cli.md) for the full reference and
[cli-json.md](cli-json.md) for the JSON output.

## Look at a configuration and its run cases

```console
$ ravl check test.avl
 Mach =    0.0000

    0 Bodies
    5 Solid surfaces
   41 Strips
  294 Vortices

    4 Control variables
    0 Design parameters
test.avl: loaded, 5 surfaces and 0 bodies (images included), 0 warnings
test.run: 1 run case, 0 warnings
```

Which run cases need trim, and which constraints drive them (the notes go
to stderr after the run cases):

```console
$ ravl runcases vanilla.run --needs-trim
$ ravl runcases vanilla.run --json --case 2
```

## Solve and trim

`ravl solve` runs a run case as AVL's OPER menu does: directly when every
variable is set by its own value, else trimmed with AVL's Newton loop.
`ravl trim` always goes through the Newton loop and prints its steps.

```console
$ ravl solve vanilla.avl
$ ravl trim plane.avl
$ ravl trim bd.avl --case 2 --max-iterations 10
```

Trim to a lift coefficient instead of the run case's alpha constraint:

```console
$ ravl trim plane.avl --cl 0.5
$ ravl trim plane.avl --cl 0.5 --json --output plane-cl.json
```

## Sweep alpha

Each `--alpha` (and `--beta`, `--mach`, `--control NAME=DEG`) sets that
variable directly for the case; run one command per point:

```console
$ ravl solve test.avl --alpha 0
$ ravl solve test.avl --alpha 2
$ ravl solve test.avl --alpha 4 --json --output alpha-4.json
```

Several run cases of a file at once, as lists and ranges:

```console
$ ravl solve vanilla.avl --case 2-4 --json --output cases.json
$ ravl derivs vanilla.avl --body --case 1,3
```

## Write AVL's machine-readable files and compare them

`--mrf` writes the files AVL's MRF menu writes. `ravl diff-mrf` compares
two such files number by number (here a direct solve against a trim of the
same case):

```console
$ ravl solve plane.avl --mrf mrf
$ ravl trim plane.avl --mrf trimmed
$ ravl diff-mrf mrf/ft-1.txt trimmed/ft-1.txt
every number is equal
mrf/ft-1.txt and trimmed/ft-1.txt agree to 1e-6: 28 lines, 33 numbers
```

## Hinge moments, loads and eigenvalues

```console
$ ravl hinge b737.avl
$ ravl shear vanilla.avl --case 3 --json
$ ravl modes supra.avl --case 1 --eig supra-eig.txt
```
