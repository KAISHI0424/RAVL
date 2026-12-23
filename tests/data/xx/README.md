# XX sessions (T752)

Plain AVL 3.52 (`tools/build_avl.sh`) runs `OPER`, `XX` (every run case in
order) on four samples:

```
cd reference/avl-3.52/runs
for n in vanilla bd supra b737; do
  GFORTRAN_UNBUFFERED_ALL=y <avl> $n.avl < ../../../tests/data/xx/$n.keys \
    > ../../../tests/data/xx/$n.log
done
```

`crates/volar-aero/tests/xx.rs` compares `Session::execute_all` with the logs.
