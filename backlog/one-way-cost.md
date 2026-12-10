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

## What each body's walk with guesses did (9 Dec, 0.138.1, one thread)

Logged with a scratch patch (not kept). The 15 bodies walked again since 0.138.0 are of two kinds.
Every one of them proves nothing more in the walk that's kept:

- **Nothing guessed** (`binary`, 20 ms; `leading`, 0.7): `binary`'s `about` has only `[false,
  false]` entries (no proof takes a bound of any place), and `leading`'s one place wasn't known as
  its loop started (`self.next` is first read in the loop's condition). The walk with guesses is
  the first walk again.
- **Every guess falls in the first walk with them** (`dump`, `lex_between`, `number`, `fstring`,
  `hole`, `quoted`, `format_pieces`, `render`, `flat_width`, `align_comments`, `trailing`): each
  is a guess that a value only goes down, of one the loop adds to (`i = i + 1`, `width = width +
  n`), asked because an overflow or index proof takes its upper bound. `fits` and
  `first_line_fits` guess `width` both ways: up falls (`width = width - n`, `n` maybe 0), down
  holds and proves nothing, two walks.

The 20 others guess counts (step 123), and those kept walks do prove more (`expr_inner` 3 against
1): not this item's.

## The design chosen (not built yet)

Simulate the first walk with guesses at the end of the first walk, with no walk:

- **At each loop's head in the first walk** (`one_way_at` when `!guesses.on`): the terms it would
  guess of (`terms_before` without its `on` check, then what the head forgot, as `one_way_at`
  filters, but not `said` or `about`), each read at the head (`read_place` or `measure_at`, as
  `guess()` does), with whether it could be guessed one way (has a `site`, isn't a variable a
  `for` counts with), and the head's facts (`share()` then `clone()`, cheap) for `said` later.
  Also note if a count could be guessed (`guesses_at`'s filter: a bounded `for` assigning an
  integer).
- **At each reachable edge back** (`back_edge`, beside `check_guesses`): each such term's value
  read there, and the facts.
- **At the end of the first walk** (`mir_walk`, if `about` isn't empty): the candidates are the
  terms whose start is said (by the head's facts) and whose ways `about` asks. Each candidate
  is proved at each recorded edge as `check_guesses` would, `t >= t₀` or `t <= t₀`, from the edge's
  facts and *every* term of every loop pinned to its start (`t_head == t₀`): the first time round.
  One that fails is refuted at that edge. Pass these to `houdini` as its starting `refuted`; if
  no candidate is left and no count could be guessed, don't walk again.
- **Why it keeps lemma O2 and loses nothing 0.138 found**: pinning assumes more than the guesses
  do (`t_head == t₀` implies both ways), so a model where a guess fails with the pins is one where
  it fails with the guesses: what's refuted here would be refuted in the first walk with guesses,
  but where that walk's facts differ (a count's `most` isn't pinned). Pinning can miss a
  refutation (an inner loop's head pinned hides an outer one): that costs a walk, never a guess.
  The proof is `logic::valid_in(edge facts ++ pins ++ laws, goal, kinds, contradictions)`.
- Tried first and set aside: a proof that it moved strictly the other way (misses `fits`'s
  `width - n`); a proof that it went that way each time, as D4 (loses `r = 1` on one path and
  `r * 2` on the other, the doc's exercise 3); and patterns in the MIR (`i = i + 1`), fragile.

## Other ways considered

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
