[← Backlog](../BACKLOG.md)

# Tests of t-libs' `matrix`

Found by the review of t-libs, 18 Dec 2026.

`matrix` is the one package of t-libs with no `tests/lib.t`. It's tested only through `nn`'s
tests, which check layers' gradients against central differences, and through `cuda`'s and
`nn_gpu`'s, which compare with it on a GPU. Each change below was made to a copy, and `nn`'s 14
tests run on 0.143.0:

- `mul_tn_add` leaving out the rows past the last multiple of 4: all pass. It gives a `Linear`'s
  weights' gradient, `xᵀ dy`, so a batch of 5 would learn from 4 of them. `nn`'s tests check
  those gradients at a batch of 4 alone. `nn_gpu`'s use batches of 5, 3 and 1, so they would
  see it, but only on a GPU.
- `argmax` always giving 0: all pass. t-mnist counts what it got right by it.
- `mul_tn_add`'s blocks of 4 leaving out their fourth row: one fails.
- `mul_add` leaving out what's past the last multiple of 4: four fail.
- `sum_rows` leaving out row 0: one fails.
- `transpose` leaving out the last column: four fail.

`reshape`, `scale`, `mul_tn` and `into_list` are exported, and neither a test nor any of t-libs'
dependents calls them.

A `matrix/tests/lib.t`, as every other package has, that checks:

- each product and each `_add`, at inner sizes that are and aren't multiples of 4, against the
  sums written out, to the bit, as each adds in order;
- `argmax` of ties (the first), of a NaN (never the greatest) and of a row of one;
- `reshape` (`None` unless it's as many), `transpose`, `scale`, `add_row` and `sum_rows`.
