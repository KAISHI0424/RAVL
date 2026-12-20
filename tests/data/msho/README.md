# The top-level MSHO, recorded (T1544)

Plain AVL 3.52 (`tools/build_avl.sh`) started as `avl plane` and as
`avl supra` in a copy of `reference/avl-3.52/runs`, with the same
keystrokes (`plane-msho.keys`, `supra-msho.keys`); the `.log` files are the
terminal text:

```
cp -r reference/avl-3.52/runs /tmp/mhrec && cd /tmp/mhrec
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> plane < <here>/plane-msho.keys > <here>/plane-msho.log
GFORTRAN_UNBUFFERED_ALL=y xvfb-run -a <avl> supra < <here>/supra-msho.keys > <here>/supra-msho.log
```

`MSHO` (MASSHO about the `.avl` file's reference point, a dashed line,
APPSHO), OPER and a blank line out, `MSHO` again, `quit`.
`crates/ravl-cli/tests/replay.rs` replays both byte for byte.
