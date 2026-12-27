[← Backlog](../BACKLOG.md)

# What t-chess's tests miss

Found by the reviews of t-chess, 21 and 27 Dec 2026, on t 0.152.0. The rules are right: 12,400
random games, 2.5 million moves, got the replies python-chess says they should (the board, check,
mate, stalemate, dead material, claims, illegal moves), and the legal moves match perft's published
counts. But the tests would pass if they weren't. Broken in 82 ways, one at a time, the game passes
them with 51, and 44 of those are wrong. Among them:

- **Castling**: Black's, or the queen's side, can go altogether. A rook or a Black king that has
  moved can castle, and so can a king in check, or over a piece.
- **En passant** can open the king's rank to a rook: `en_passant_cannot_expose_king` has the pawn
  leave the king's file, which any move of it would.
- **A pawn** can go two squares from any rank.
- **Repetition** can count a position again whose castling rights are gone, or whose en passant is.
- **Too little to mate with** can be a pawn, a queen, or a bishop and a knight.
- **Claims**: the fifty-move rule can go, or start a half-move late, and `claim f6g8` can want a
  position four times.
- **An offer** can be accepted by who made it, and never lapse.
- **`a7b8b`** can make a queen.
- **The computer** can see nothing in promoting, or in taking en passant.

`tests/games/ai-mate.txt` starts with `two`: a game of two players, to White's mate.

## To do

`git apply` [tests.patch](t-chess-tests/tests.patch), made on t-chess's `d62b30c`. `tests/run.sh`
passes with it on 0.152.0, and takes a second more. It has:

- in `moves.t`, `castling_rights`, `en_passant_cannot_open_the_rank` and `perft_counts`, of three
  positions;
- in `rules.t`, `what_makes_a_position`, `what_can_mate` and `what_can_be_claimed`. For the last,
  the condition that `main` said three times, "fifty moves or three times", is `rules::claimable`:
  a game that gets to the fifty moves would add 2,300 lines to `main.run`;
- in `computer.t`, `takes_en_passant_and_promotes`;
- two games of two players, `claim-move` and `lapsed`, and `ai-mate` named `mate`. The replies of
  the eleven there were don't change.

`tests/run.sh` takes 23 s, 19 of them the games in the interpreter, one after another. Played at
once, each by its name (`t test --interp main.t games/fivefold`), the longest took 8.5 s, so do that
too.

With the patch the tests catch all but seven, which are right to pass:

- four change nothing in a game: the two tests that a piece isn't taking a king, and the two that
  the rook to castle with is there, which its right to castle says already;
- `claim e7e8n`'s knight is never asked for, as a pawn's move ends both counts;
- and two are the computer's taste: a bishop worth a knight, and 8 for 9 in what a piece that can be
  taken costs.
