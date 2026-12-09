[← Backlog](../BACKLOG.md)

# One-way guesses that fall in the first walk with them

Step 130 (0.138.0) walks a body again with one-way guesses wherever its first walk left a proof
undone that takes a bound of a place a loop changes (`Guesses::about`, D3 of
`docs/130-one-way.md`). Its PR said t-fmt's check went from 0.796 to 0.800 s. Retrospective 29
measured 3 to 4%: t-fmt's `main.t` at its 0.138.0 pin, best of 15 interleaved, 783 ms on 0.137.0
and 814 on 0.138.0 (medians 798 and 824); its 0.136.2 pin's code, 785 and 807. The local build
and the release's agree.

## Where it goes

Counted with a log in `walk_mir_as` (a scratch patch, not kept), one thread: on 0.137.0, 20 of
t-fmt's bodies are walked again, 43 walks, 234 ms beyond their first walks; on 0.138.0, 35
bodies, 75 walks, 390 ms. The 15 new ones (`format_pieces` 29.5 ms more, `lex_between` 14.1,
`binary` 17.6, `hole` 9.0, `render` 7.9, `fits` 7.6 in three walks, and nine of under 5) each
end with proofs still undone, and the C t-fmt compiles to is the same on both, to the byte: the
walks prove nothing more.

A typical one, t-fmt's `Trivia::leading`:

```rust
while let Some(h) = self.comments.get(self.next) {
    ..
    self.next = self.next + 1;
}
```

The proof that `self.next + 1` fits fails, and takes an upper bound of `self.next`, so the walk
with guesses guesses that it only goes down, which the `+ 1` refutes at the end of the body: the
second walk drops its one guess and keeps the first.

Programs whose proofs fail pay more. Of 300 by `scripts/loops.py` (seed 29), `t check` took
87.7 s in all on 0.136.2 and 114.7 s on 0.138.1, the same verdicts; 34 took half as long again,
ten over a second. Three enumerated loops, one in another, adding to a `u64` that can overflow,
take 0.97 s on 0.137.0 and 1.84 s on 0.138.0, five walks where there were three:

```rust
fn f(n: usize, m: usize, k: { k: usize | k > 0 }) -> u64 {
    let mut acc: u64 = 0;
    for (q0, i0) in (0..m).enumerate() {
        for (q1, i1) in (1..i0).enumerate() {
            for (q2, i2) in (0..m).enumerate() {
                acc = acc + (i0 * i1 + q1 * q0 + i2) as u64;
            }
        }
    }
    acc
}
```

## What to try

- The way each term went, tested in the first walk, as D4 does for a variable a `for` counts
  with in the second stage (`Guesses::steps`): at each edge back, `t <= t_head` and `t >=
  t_head`, of the head's value; and only a guess of a way it went is made. It costs proofs in
  every first walk with a loop, most of which fail nothing: so only of places a failed proof
  could be of, which the first walk doesn't know until its end. Maybe the test only where a
  walk with guesses is made anyway, as its first round.
- Or from the MIR, with no proof: a place assigned its own value plus a positive constant on
  some path doesn't only go down, one minus a constant doesn't only go up; `push` and `pop` the
  same for a list's length. Cheap, and wrong only where the path can't be taken, which loses a
  guess (completeness), never a proof (lemma O2).

Either keeps lemma O2: what's asked decides only which guesses are made. Bound the work in
`tests/proof_work.rs` (a loop like `leading`'s, and one where the guess holds), and take t-fmt's
check again, interleaved with 0.137.0's, 15 rounds.
