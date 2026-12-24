# Design variables on the command line

An AVL configuration can name **design variables**: a `DESIGN` line under a
section gives a name and a weight, and the section's incidence (`Ainc`)
moves by the weight times the variable's value (AVL's `DELDES`, in
degrees). AVL sets them in OPER's `D` menu; they are zero until then. VOLAR's
commands take them with `--design NAME=VAL`, once per variable; the others
stay zero, as in AVL. A name the configuration doesn't have is refused with
one line that lists its design variables (exit code 1, see
[cli-exit-codes.md](cli-exit-codes.md)).

## Subcommands

These subcommands take `--design`:

- `volar solve`
- `volar derivs`
- `volar hinge`
- `volar trim`
- `volar shear`
- `volar run`
- `volar loads`
- `volar survey`
- `volar pressures`
- `volar grid`
- `volar polars`
- `volar stall`

The design variables apply to every state the command solves. When a run
case needs trim, the trim is done with them too, so the trimmed controls
and angles are those of the changed geometry. `volar grid` can also sweep a
design variable as one of its `--vary` axes.

## Examples

`testdes.avl` (AVL's sample) has five design variables, `Des1` to `Des5`.
Its default run case is solved without trim:

```console
$ volar solve testdes.avl --design Des2=3
$ volar derivs testdes.avl --design Des1=2 --design Des3=-1
$ volar loads testdes.avl --design Des2=3 -o testdes-loads.csv
$ volar grid testdes.avl --vary alpha=0:4:3 --design Des2=3 -o testdes-grid.csv
```

`volar check --designs` lists where each design variable acts (each DESIGN
line's surface, section and weight):

```console
$ volar check testdes.avl --designs
```

## JSON

With `--json`, `volar solve` and `volar run` give each case a `designs`
array (each variable's `name` and its value as `deflection`). `volar polars --json`,
`volar loads --json` and `volar stall --json` give a `designs` object, every design variable of the
configuration with its value, empty when there are none (see
[cli-json.md](cli-json.md)).
