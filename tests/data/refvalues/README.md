# Zero, negative and non-finite reference values (T366)

Each `plane-<name>.avl` is `reference/avl-3.52/runs/plane.avl` with only its
`Sref Cref Bref` line (line 10) changed:

| file | line 10 |
|---|---|
| `plane-sref0` | `0.0 1.0 15.0` |
| `plane-cref0` | `12.0 0.0 15.0` |
| `plane-bref0` | `12.0 1.0 0.0` |
| `plane-negative` | `-12.0 -1.0 -15.0` |
| `plane-sref-nan` | `NaN 1.0 15.0` |
| `plane-bref-inf` | `12.0 1.0 Inf` |

Each `<name>.log` is plain AVL 3.52 (`tools/build_avl.sh`) with the
keystrokes in `session.keys` (alpha 3, beta 2, p'b/2V 0.05, qc/2V 0.02,
r'b/2V 0.03, then `X`), run in a folder holding only the `.avl` file (no
`.run` or `.mass`):

```
for f in tests/data/refvalues/plane-*.avl; do
  tmp=$(mktemp -d); cp "$f" "$tmp/"
  (cd "$tmp" && GFORTRAN_UNBUFFERED_ALL=y <avl> "$(basename "$f")" \
     < tests/data/refvalues/session.keys > out.log 2>&1)
  cp "$tmp/out.log" "${f%.avl}.log"
done
```

AVL replaces a value of zero or less by 1 (INPUT: `IF(SREF .LE. 0.) SREF = 1.`)
and prints the listing with it. A NaN is kept: `Sref = NaN` gives NaN
coefficients without a warning. An infinite `Bref` gives NaN trim steps and
"Cannot trim.  Pitch rate too large." (the rates are divided by it).
`crates/volar-aero/tests/reference_values.rs` checks VOLAR against the logs;
VOLAR refuses NaN and infinite values (`SolveError::Reference`).
