# Design variables on the command line

An AVL configuration can name **design variables**: a `DESIGN` line under a
section gives a name and a weight, and the section's incidence (`Ainc`)
moves by the weight times the variable's value (AVL's `DELDES`, in
degrees). AVL sets them in OPER's `D` menu; they are zero until then. RAVL's
commands take them with `--design NAME=VAL`, once per variable; the others
stay zero, as in AVL. A name the configuration doesn't have is refused with
one line that lists its design variables (exit code 1, see
[cli-exit-codes.md](cli-exit-codes.md)).

## Subcommands

These subcommands take `--design`:

- `ravl solve`
- `ravl derivs`
- `ravl hinge`
- `ravl trim`
- `ravl shear`
- `ravl run`
- `ravl loads`
- `ravl grid`
- `ravl polars`

The design variables apply to every state the command solves. When a run
case needs trim, the trim is done with them too, so the trimmed controls
and angles are those of the changed geometry. `ravl grid` can also sweep a
design variable as one of its `--vary` axes.

## Examples

`testdes.avl` (AVL's sample) has five design variables, `Des1` to `Des5`.
Its default run case is solved without trim:

```console
$ ravl solve testdes.avl --design Des2=3
$ ravl derivs testdes.avl --design Des1=2 --design Des3=-1
$ ravl loads testdes.avl --design Des2=3 -o testdes-loads.csv
$ ravl grid testdes.avl --vary alpha=0:4:3 --design Des2=3 -o testdes-grid.csv
```

`ravl check --designs` lists where each design variable acts (each DESIGN
line's surface, section and weight):

```console
$ ravl check testdes.avl --designs
```

## JSON

With `--json`, `ravl solve` and `ravl run` give each case a `designs`
array (each variable's `name` and its value as `deflection`). `ravl polars --json` and
`ravl loads --json` give a `designs` object, every design variable of the
configuration with its value, empty when there are none (see
[cli-json.md](cli-json.md)).
