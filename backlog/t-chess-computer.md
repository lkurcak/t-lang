[← Backlog](../BACKLOG.md)

# t-chess's computer can't see a mate

Found by the review of t-chess, 27 Dec 2026, on t 0.152.0.

`computer::score` gives a check 40, a two-hundredth of a promotion, and never asks whether it's
mate. Nor does it know a stalemate, or that a position has stood before. So it wins all of the other
side's pieces and then goes back and forth till the game is drawn. Against 300 players who move at
random:

| The computer | Mates | Fivefold | Stalemate | Not over |
|---|---|---|---|---|
| Now | 77 | 211 | 12 | |
| Sees mate and stalemate | 258 | 42 | 0 | |
| And keeps from repeating | 290 | 0 | 0 | 7, and 3 by the seventy-five moves |

It could mate in one 1,224 times, and did 77 times. Half the games ended with it 35 points of pieces
ahead or more. "Not over" is after 400 half-moves.

## What was tried

Each in a copy, where `t check --deny-warnings` passes and every test but `fivefold`:

- In `score`, once `next` is played, which makes it `with alloc`:

  ```text
  if !any_move(&next) {
      return if checked(&next, next.white) { 100000 } else { -100000 };
  }
  ```

- Then `computer(&game, &history)`, which `score` takes too, and 1,000 less for a move with
  `repetitions(history, &next) > 0`.

It still looks one move ahead, so it's the simple opponent the README says, and the README's list of
what it favors gets mate.

## The transcript

`tests/games/fivefold.txt` is a game against the computer, which then plays another: with the first
change it mates (`e7e2`) before the moves run out. So that game can stay as the computer's mate, which
no game has now, under a name that says so. Fivefold gets one of two players: `two`, then `g1f3`,
`g8f6`, `f3g1`, `f6g8` four times. `main.run` is written again with `t test --bless main.t`, a
deliberate change, and what its intro says of the old game's answers no longer holds for those two.
