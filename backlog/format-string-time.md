[← Backlog](../BACKLOG.md)

# A format string's check time

Found by the review of T of 26 Dec 2026, on 0.152.0. `t check` of a program whose one long line is
`out.line(&f"{a} | {b} | {a} | ..")`, in seconds, 0.26 of them for a program with nothing in it:

| holes | today | joined two by two |
|---:|---:|---:|
| 4 | 0.27 | 0.26 |
| 8 | 0.37 | 0.27 |
| 12 | 0.87 | 0.29 |
| 16 | 2.5 | 0.31 |
| 20 | 6.8 | 0.38 |
| 24 | 16.4 | 0.40 |
| 40 | over 50 | 0.74 |

It has been so since at least 0.100.0. T's own programs have seven holes at most, so none shows it. A
row of a table or a line of a CSV file would.

## Why

`Rewrite::format` (`src/check/modules.rs`) joins the pieces from the back, `cat(p1, cat(p2, cat(p3,
..)))`, so the type, `Cat<A, Cat<B, Cat<C, ..>>>`, is as deep as there are pieces, two a hole. 98% of
the time is in the refinement walk (`call_trees`, `src/check/refine/targs.rs`), which goes over every
position of each call's types. For each it walks down from the top (`type_at`), and copies what's left
of the type at every step (`child`, `solved`). Together that's about the fifth power of the holes.

## Tried

Joining the pieces two by two, then what that gives, and so on, makes the type as deep as the
logarithm. A `Cat` writes its first and then its second, so what's written is the same, and so is the
order the holes are worked out in. In place of the `while let` at the end of `format`:

```text
while parts.len() > 1 {
    let mut joined = Vec::new();
    let mut left = std::mem::take(&mut parts).into_iter();
    while let Some(a) = left.next() {
        joined.push(match left.next() {
            Some(b) => call(self, "cat", vec![a, b], span),
            None => a,
        });
    }
    parts = joined;
}
match parts.pop() {
    Some(whole) => whole.kind,
    None => ExprKind::Str(String::new()),
}
```

`golden`, `docs`, `api`, `cli`, `refinement_diagnostics` and `proof_work` pass with it as they are.
The doc of `format` and lemma F2 of `docs/43.1-formatting.md` show the old nesting.

Having `type_at` walk by reference, with the type solved once, took 20 holes from 6.7 s to 3.9 alone.
It's worth less, but it's of every deep type: 80 `[`s around a value take 8.6 s. Chains of iterator
adapters are fine: 16 `map`s take a second.

## To do

The change, those two docs, and a test that a line of 40 holes is checked in about the time one of 4
is, by proofs counted or steps, as `tests/proof_work.rs` does, not by the clock.
