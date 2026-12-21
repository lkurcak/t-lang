[← Backlog](../BACKLOG.md)

# What t-chess's tests miss

Found by the review of t-chess, 21 Dec 2026.

`tests/run.sh` passes on 0.145.0 in 20 s: the 9 unit tests and the 11 games of `main.run`
compiled, then the games interpreted. The rules are right: the legal moves match the published
perft counts from three positions (below). But the tests would pass if they weren't, and two of
the computer's terms could go without any test failing. Each change below was tried in a copy
of the repo.

## The legal moves

- **`safe` can skip `apply`.** Written as two `put`s that move the piece, it takes no pawn en
  passant, and all 20 tests pass. In `en_passant_cannot_expose_king` the pawn leaves the king's
  file, so any move of it is refused. En passant's own case has no test: the two pawns leave the
  king's rank together. This test passes now and fails with that `safe`:

  ```rust
  #[test]
  fn en_passant_cannot_open_the_rank() {
      let mut g = initial();
      for s in 0..64u8 {
          put(&mut g, s, None);
      }
      put(&mut g, 32, Some(Piece { kind: King, white: true })); // a5
      put(&mut g, 63, Some(Piece { kind: King, white: false })); // h8
      put(&mut g, 39, Some(Piece { kind: Rook, white: false })); // h5
      put(&mut g, 36, Some(Piece { kind: Pawn, white: true })); // e5
      put(&mut g, 35, Some(Piece { kind: Pawn, white: false })); // d5, from d7
      g.ep = Some(43); // d6
      assert(legal(&g, 36, 44));
      assert(!legal(&g, 36, 43));
  }
  ```

- **No perft.** A move generator is tested by counting the sequences of legal moves of each
  depth from a position, against published counts. A `perft` in `moves.t` of `moves` and
  `apply` (with a queen, its sum by `saturating_add`) gives these, in about a second compiled:

  | Position | Depth | Count |
  |---|---|---|
  | The start | 4 | 197,281 |
  | "Position 3", `8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -` | 4 | 43,238 |
  | Kiwipete, `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -` | 3 | 97,862 |

  Position 3 catches the `safe` above at depth 2. None of the three promotes within its depth:
  deeper, the counts differ, as a `Move` here has no promotion and perft counts four.

## The computer

- **Its promotion and en passant terms.** `score`'s `score += 8000` for a promotion and
  `score += 1000` for taking en passant can each be dropped with every test passing. The
  computer plays in two games, `fivefold` (27 moves) and `quit` (one), and promotes or takes en
  passant in neither. `plays_a_legal_move` checks only its first move. Its check term (`+ 40`),
  what a piece left to be taken costs and the middle's pull are each caught by `fivefold`.
- **`tests/games/ai-mate.txt` is a game of two players.** It starts with `two`, and its moves are
  ones nobody would choose (`b1a3`, then `a3b1`), up to White's mate. Its name says it's the
  computer's. No game against the computer ends in mate.

## What to do

- In `moves.t`: `en_passant_cannot_open_the_rank`, and `perft` with the three positions.
- In `computer.t`: a test where the computer promotes a pawn, and one where it takes en passant,
  each in a position where without the term it would play another move.
- Rename `ai-mate` for what it is, as `mate`, in `tests/games/` and in `main.run`'s two lines that
  name it. The replies don't change, so `main.run` isn't blessed.
