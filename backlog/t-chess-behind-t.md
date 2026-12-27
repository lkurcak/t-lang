[← Backlog](../BACKLOG.md)

# t-chess behind T

Found by the review of t-chess, 27 Dec 2026, on t 0.152.0.

## FRICTION.md says T lacks what it has

It's there as evidence for T's steps, so a gap that's closed is wrong evidence. Three entries:

- "No match guards (by design)": T has them since 0.137.0 (`docs/129-guards.md`).
- "`copied` of any iterator and `&` patterns are still missing": `for &(dx, dy) in KNIGHT.iter()`
  checks since 0.137.0. `copied` of another iterator, as a `filter`'s, is still missing.
- "`dead_material`'s still writes its own, as a range isn't a bounded iterator yet": one of `usize`s
  is since 0.132.0, and `for i in 0..64usize`, with `i as u8` for the square, needs no `invariant`.
  One of `u8`s still isn't, so the loop as it is needs its own.

And the fivefold game takes 5 to 8 s in the interpreter, not 15. `saturating_add` is still no method,
though the error now says which function to call.

## The code, 31 lines fewer

Tried in a copy with the tests of [what the tests miss](t-chess-tests.md), which all pass; 3,000
random games got the replies python-chess says they should. t-chess's `CLAUDE.md` says not to follow T
"unless asked", which is what [its place in T](t-chess-standing.md) is about. Six pull requests have
dropped a workaround all the same.

- **`moves::through` is `safe`.** It takes the king from its square, puts it on the next and asks
  whether it's in check, which `safe(g, from, base + 1)` does. It goes, and `castles`' `king` with it.
  This one has nothing to do with T's version.
- `apply`'s `match` with an `if` in its arm is a guard, `Some(q) if q.kind == Pawn && last`, and so is
  the one on a bishop's color in `dead_material`, whose three `return false` arms are one,
  `Pawn | Rook | Queen`.
- `if let Some(t) = step(..) && at(g, t) == ..`, one `if` where there are two or three, in six places.
- `for (dx, dy) in KNIGHT` and `for dx in [-1i8, 1]`, with no `.iter().copied()` or `*dx`.
- `computer` ends with `let (_, m) = best?; Some(m)`.
