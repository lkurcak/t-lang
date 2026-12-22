# 5. Life on a torus

Conway's Game of Life is played on a board of cells, each alive or dead. Every cell has eight
neighbors, the cells that touch it, and the whole board moves on a generation at a time: a cell
with three live neighbors is alive in the next generation, a live cell with two stays alive, and
every other cell is dead. This chapter's program reads a board and prints it four generations
on. Given a glider, in `glider.txt`:

```text,file=glider.txt
......
..#...
...#..
.###..
......
......
```

it prints the glider a cell further down and a cell to the right, which is all a glider does:

```text,finished
$ t main.t < glider.txt
......
......
...#..
....#.
..###.
......
```

The board here has no edge. The row above the top one is the bottom one, and the cell left of
the first in a row is the last: a rectangle joined up that way is a torus, the surface of a
ring, and a glider on it comes back round.

The program is here for a type that keeps a promise. A board is `width` cells by `height`, kept
in one list, and the promise is that the list is `width * height` long. Whoever makes a board
has to prove that. Whoever has one may rely on it. And the functions around it say in their
signatures what they need of their arguments and what they give back, so that the checker can
hold each call to it. With those two, no cell of the board is ever looked for outside the list,
and that's known before the program has run once.

It's also the first program in more than one file, and the first that comes with tests.

## A board, first try

The program is two files. `main.t` is where it starts, and for now that's nearly all it does:

```rust,file=main.t
mod board;

fn main() {}
```

`mod board;` says the program has a *module* called `board`, in the file `board.t` beside this
one. A module is a part of a program with a name: what's in it is `board::` something from
outside. Here is a first `board.t`:

```rust,file=board.t,part=use
//! A board of Life: cells in rows, on a torus.

use alloc::list::List;
```

```rust,file=board.t,part=board
/// `height` rows of `width` cells each, `true` for a live one.
#[derive(Discard)]
pub struct Board { width: usize, height: usize, cells: List<bool> }
```

```rust,file=board.t,part=impl
impl Board {
    /// Is the cell in column `x` of row `y` alive?
    pub fn alive(&self, x: usize, y: usize) -> bool { self.cells[y * self.width + x] }
}
```

A comment that starts `//!` says what the file it's in is for, as `///` says it of what follows.

A *struct* is a type made of named parts, its *fields*: a `Board` is a `width`, a `height` and
`cells`, together. If `b` is a `Board`, `b.width` is its width.

The cells are in one list, row after row: the first `width` of them are row 0, the next `width`
are row 1. So the cell in column `x` of row `y` is at `y * width + x`.

`impl Board` holds the functions that belong to the type, its *methods*. A method's first
parameter is `self`, the board it's called on: `b.alive(2, 3)` calls `alive` with `b` as
`self`. Written `&self`, it's lent, to read. `bool` is the type of `true` and `false`.

`pub` is for other modules: `main.t` can name `Board`, and call `alive`. The fields aren't
`pub`, so outside `board.t` nobody can read them, change them, or make a `Board` out of three
values of their own. Everything that touches the inside of a board will be in this file.

```text
$ t check main.t
type error: can't prove `i < self.len()` for argument `i` of `index`
  --> board.t:11:66
   |
11 |     pub fn alive(&self, x: usize, y: usize) -> bool { self.cells[y * self.width + x] }
   |                                                                  ^^^^^^^^^^^^^^^^^^
   = note: required condition: x + y * (*self).width < (*self).cells.len()
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: 0 <= x; x <= 2 * core::num::greatest::<isize>() + 1; 0 <= (*self).cells.len(); (*self).cells.len() <= core::num::greatest::<isize>()
```

It's chapter 2's refusal: an index, and nothing that says it's inside the list. And as there,
the checker is right. Nothing stops a caller asking for column a million, and nothing says the
list has anything to do with `width` and `height` at all: a `Board` of width 3 and height 2 with
an empty list is a perfectly good value of this type.

Chapter 2's cure was an `if` around the index. It would work here too, and it would be wrong
twice over. Every look at a cell would cost a test, in the innermost loop of the program. And
what would `alive` say when the test failed? Any answer would be a lie about a cell that isn't
there.

## A type that keeps a promise

The other cure is to say what's true. Two things are: the list is as long as the board is big,
and callers ask for cells that are on the board.

```rust,file=board.t,part=board
/// `height` rows of `width` cells each, `true` for a live one.
#[derive(Discard)]
pub struct Board {
    width: usize,
    height: usize,
    cells: { c: List<bool> | c.len() == width * height },
}
```

```rust,file=board.t,part=impl
impl Board {
    /// A board with no live cell, or `None` if it would have more cells
    /// than a `usize` counts.
    pub fn new(
        width: usize,
        height: usize,
    ) -> Option<{ b: Board | b.width() == width && b.height() == height }> {
        let cells = List::filled(checked_mul(width, height)?, false);
        Some(Board { width, height, cells })
    }

    /// How many cells are in a row.
    #[measure]
    pub fn width(&self) -> usize { self.width }

    /// How many rows there are.
    #[measure]
    pub fn height(&self) -> usize { self.height }

    /// Is the cell in column `x` of row `y` alive?
    pub fn alive(
        &self,
        x: { x: usize | x < self.width() },
        y: { y: usize | y < self.height() },
    ) -> bool { self.cells[y * self.width + x] }

    /// Makes the cell in column `x` of row `y` alive, or dead.
    pub fn set(
        &mut self,
        x: { x: usize | x < self.width() },
        y: { y: usize | y < self.height() },
        alive: bool,
    ) ensures self.width() == old(self.width()) && self.height() == old(self.height()) {
        self.cells[y * self.width + x] = alive;
    }
}
```

`t check main.t` finds no error in that. (It does warn that nothing uses any of it, which is
true, and will be until `main` does.) There's a lot that's new in those lines, and all of it
is one idea.

`{ c: List<bool> | c.len() == width * height }` is a type: the `List<bool>`s, call one `c`, of
which `c.len() == width * height` is true. A type with a condition is a *refined* type, and it
can go wherever a type goes. As a field's type, it's a promise about every `Board` there will
ever be, and the checker holds both sides to it. (A number's type can have one as well as a
list's: a field `head: { h: usize | h < 8 }` is always a place in an array of eight.)

Where a `Board` is made, the promise has to be shown. That's `Board { width, height, cells }`
in `new`, which makes a board of those three values. `List::filled(n, false)` is a list of `n`
times `false`, and it says so in its signature; `checked_mul` says that what it gives in a
`Some` is the product. From those two the checker has the promise, and lets the board be made.
(The `?` is chapter 4's, on an `Option`: a `None` there is `new`'s `None`. A board a million
million cells each way has more cells than a `usize` counts, so there's no such board.)

Where a `Board` is read, the promise is known. In `alive`, `self.cells` is as long as
`self.width * self.height`, whoever made the board and whatever was done to it since.

The other half is in the parameters: `x: { x: usize | x < self.width() }` is a column that's on
the board. A refined parameter is the function *asking*. Every call of `alive` now has to show
that its column is below the board's width and its row below the height, as every use of
`counts[i]` had to show `i < 26`: the proof has moved from inside `alive` to its callers, who
know where their coordinates came from.

And now the index is proved. Since `y < height`, `y` is at most `height - 1`, so `y * width` is
at most `width * height - width`, and adding an `x` below `width` stays below `width * height`,
which is the length of the list. That's the checker's work, done once, here. A program built
with `--release` has nothing of it left but the multiplication and the addition; one built
without looks again as it runs, in case the checker itself was wrong.

`width()` and `height()` are there so that signatures can talk about a board. A signature is
read by callers, in other modules too, and can't name fields they can't see. A method marked
`#[measure]` is one the checker may use in conditions: it takes `&self` alone, has no effects,
and its body is simple enough for the checker to read as a definition. `len()` is a measure of
lists, slices and strings, which is how conditions have been naming lengths since chapter 2.

Results can be refined too, and that's a function *giving*. `new`'s says that the board it
gives has the width and the height it was asked for. And `set`, which changes a board it's
lent, gives its promise with `ensures`: a condition that's true when the function returns,
where `old(..)` is what something was when it was called. It says the board is as big after as
before. That may seem too obvious to write down. But a caller knows of a function only its
signature, never its body, so that a body can change without any caller being checked again.
With no `ensures`, a board that's been through `set` would be a board of unknown size, and the
next `set` on it couldn't be proved.

The two ways of giving split the work. What's true of the result goes in the result's type,
which may say `old(..)` too. `ensures` is for the rest, what's true afterwards of the things
that were lent, and it can't name the result.

## Round the edges

A cell's neighbors are the eight around it. Counting them, first try:

```rust,file=board.t,part=one
/// 1 for a live cell, and 0 for a dead one.
fn one(alive: bool) -> { n: u32 | n <= 1 } {
    if alive { 1 } else { 0 }
}
```

```rust,file=board.t,part=neighbors
/// How many of the eight cells around one are alive.
fn neighbors(
    board: &Board,
    x: { x: usize | x < board.width() },
    y: { y: usize | y < board.height() },
) -> { n: u32 | n <= 8 } {
    one(board.alive(x - 1, y - 1))
        + one(board.alive(x, y - 1))
        + one(board.alive(x + 1, y - 1))
        + one(board.alive(x - 1, y))
        + one(board.alive(x + 1, y))
        + one(board.alive(x - 1, y + 1))
        + one(board.alive(x, y + 1))
        + one(board.alive(x + 1, y + 1))
}
```

```text
$ t check main.t
type error: can't prove `x < self.width()` for argument `x` of `alive`
  --> board.t:63:27
   |
63 |         + one(board.alive(x + 1, y - 1))
   |                           ^^^^^
   = note: required condition: x <= (*board).width - 2
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: (*board).cells.len() == (*board).width * (*board).height; x < (*board).width; y < (*board).height; 0 <= x; x <= 2 * core::num::greatest::<isize>() + 1; 0 <= (*board).width
...
```

This is `alive` asking, and `neighbors` not having the answer. `x` is on the board, which
`neighbors` asked of its own callers, and it's under `known here`. But `x + 1` is on the board
only if `x` wasn't the last column, and it may have been. (The message goes on to say the same
of `y + 1`.) The first try forgot the edges, as first tries at Life do.

The checker says nothing about `x - 1`, though that's wrong too, in column 0. It's wrong in the
other way: the subtraction would stop the program, as chapter 1's overflow did, and a function
that doesn't say `with {}` may do that. Asking `alive` for a cell that isn't there is not
something a function may do, whatever it says.

On a torus both edges have the same cure, and it's two small functions:

```rust,file=board.t,part=neighbors
/// The place before `i` of `n` in a ring: the last, before the first.
fn before(n: usize, i: { i: usize | i < n }) -> { j: usize | j < n } {
    if i == 0 { n - 1 } else { i - 1 }
}

/// The place after `i` of `n` in a ring: the first, after the last.
fn after(n: usize, i: { i: usize | i < n }) -> { j: usize | j < n } {
    if i + 1 == n { 0 } else { i + 1 }
}

/// How many of the eight cells around one are alive.
fn neighbors(
    board: &Board,
    x: { x: usize | x < board.width() },
    y: { y: usize | y < board.height() },
) -> { n: u32 | n <= 8 } with {} {
    let (left, right) = (before(board.width(), x), after(board.width(), x));
    let (up, down) = (before(board.height(), y), after(board.height(), y));
    one(board.alive(left, up))
        + one(board.alive(x, up))
        + one(board.alive(right, up))
        + one(board.alive(left, y))
        + one(board.alive(right, y))
        + one(board.alive(left, down))
        + one(board.alive(x, down))
        + one(board.alive(right, down))
}
```

`before` and `after` ask and give the same thing: a place below `n` goes in, and a place below
`n` comes out. The checker proves each against its body. In `before`, `n - 1` can't go below
zero, as there's an `i` below `n`, so `n` is at least 1; and `n - 1` and `i - 1` are both below
`n`. Then `neighbors` is plain: `left` is below the board's width because `before` gave it, and
that's what `alive` asks.

`one` gives something as well, that its result is at most 1, and so the sum of eight of them is
at most 8, which `neighbors` gives in its turn. It can't overflow, and `neighbors` can say
`with {}` now: there's no arithmetic left in it that could go wrong. Each signature here is
small, and says only what its function knows. The proof that no cell is looked for off the
board is all of them, end to end.

## Reading and writing a board

A board comes in as text, a line for each row, and goes out the same way.

```rust,file=board.t,part=use
//! A board of Life: cells in rows, on a torus.

use alloc::list::List;
use alloc::string::String;
use core::fmt::{Display, Write};
```

```rust,file=board.t,part=parse
/// The board a text draws, a line for each row and `#` for a live cell,
/// or `None` if it has no lines, or they aren't all as long.
pub fn parse(text: &str) -> Option<Board> {
    let rows: List<&str> = text.lines().collect();
    let mut board = Board::new(rows.first()?.len(), rows.len())?;
    for y in 0..rows.len() {
        let row = rows[y].as_bytes();
        if row.len() != board.width() {
            return None;
        }
        for x in 0..row.len() {
            board.set(x, y, row[x] == b'#');
        }
    }
    Some(board)
}

impl Display for Board {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        for y in 0..self.height {
            for x in 0..self.width {
                w.put(if self.alive(x, y) { "#" } else { "." })?;
            }
            w.put("\n")?;
        }
        Ok(())
    }
}
```

`text.lines()` is an iterator over the lines of a text, and `collect()` gathers what an iterator
gives into a collection, here a list, as `rows`'s type says. `rows.first()` is the first of
them, in a `Some`, or `None` if there's none. A function that isn't a method of a value is
called by its type's name: `Board::new`.

`as_bytes()` is a text as its bytes, a `&[u8]`. A string can't be indexed, as its characters
aren't all as long, but its bytes can; and `b'#'` is the byte that `#` is.

There are four indexes and two calls of `set` in `parse`, and each is proved. `rows[y]` and
`row[x]` are chapter 2's: a range up to a length gives indexes below it. For `set`, the checker
needs `y` below the board's height, and here `new`'s result does its work, as the board it gave
is `rows.len()` high. It needs `x` below the board's width, and that's the `if` three lines up,
which is there for the reader's sake too: a row that's too short is no board. And it needs both
still to be true the second time round the loop, after a `set`, which is what `set`'s `ensures`
is for.

`Display` is chapter 4's, with loops in it. `"\n"` is a line break.

## A generation, and a test

Now the game itself, first try: go over the board, and set each cell to what the rule says.

```rust,file=board.t,part=step
/// Moves a board on by a generation.
pub fn step(board: &mut Board) {
    for y in 0..board.height() {
        for x in 0..board.width() {
            let n = neighbors(board, x, y);
            let alive = n == 3 || (n == 2 && board.alive(x, y));
            board.set(x, y, alive);
        }
    }
}
```

`||` is "or", as `&&` is "and". The checker is content: every `x` and `y` is on the board. But
that's all it was asked. Nothing so far says what a generation of Life *is*, and no type could
easily say it. For what a program should compute, there are tests.

```rust,file=board.t,part=tests
#[test]
fn a_blinker_blinks() {
    let Some(mut board) = parse(".....\n..#..\n..#..\n..#..\n.....\n") else { panic("no board") };
    step(&mut board);
    assert_eq(String::of(&board).as_str(), ".....\n.....\n.###.\n.....\n.....\n");
}
```

A function marked `#[test]` is a test. It's no part of the program when that runs; `t test`
runs each of them and says which passed. A test passes if it returns, and fails if it panics.
`assert_eq(a, b)` panics unless `a` and `b` are equal, `assert(c)` unless `c` is true, and
`panic("..")` just panics, with a message: a function may always stop the program on purpose,
and in a test that's the point. `String::of(&board)` is the text that `{board}` would write.

`assert_eq` is lent the two it compares, so of two numbers it's `assert_eq(&n, &3)`. When they
differ it prints both, and for that a type of your own has to say how it's compared and how
it's shown: `#[derive(Eq, Debug)]`.

A blinker is three cells in a row. Its ends each have one neighbor, and die; the two cells
beside its middle each have three, and are born. So it turns from upright to flat, and back.

```text
$ t test main.t
test board::a_blinker_blinks ... FAILED

--- board::a_blinker_blinks
runtime error: panicked: assertion `left == right` failed
  left: ".....\n.....\n.....\n.....\n.....\n"
 right: ".....\n.....\n.###.\n.....\n.....\n"
   --> board.t:129:5
    |
129 |     assert_eq(String::of(&board).as_str(), ".....\n.....\n.###.\n.....\n.....\n");
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

0 passed; 1 failed
```

Not flat: dead. `step` killed the top of the blinker, as it should, and then went on to the
middle row and counted neighbors on a board whose top row was already the next generation.
Every cell has to be worked out from the board as it was, so the next generation needs a board
of its own:

```rust,file=board.t,part=step
/// The next generation of a board.
pub fn step(board: &Board) -> Board {
    let mut next = Board {
        width: board.width,
        height: board.height,
        cells: List::filled(board.cells.len(), false),
    };
    for y in 0..board.height() {
        for x in 0..board.width() {
            let n = neighbors(board, x, y);
            next.set(x, y, n == 3 || (n == 2 && board.alive(x, y)));
        }
    }
    next
}
```

```rust,file=board.t,part=tests
#[test]
fn a_blinker_blinks() {
    let Some(upright) = parse(".....\n..#..\n..#..\n..#..\n.....\n") else { panic("no board") };
    let flat = step(&upright);
    assert_eq(String::of(&flat).as_str(), ".....\n.....\n.###.\n.....\n.....\n");
    assert_eq(String::of(&step(&flat)).as_str(), String::of(&upright).as_str());
}

#[test]
fn a_glider_comes_back_round() {
    let Some(start) = parse("......\n..#...\n...#..\n.###..\n......\n......\n") else {
        panic("no board")
    };
    let mut board = step(&start);
    for _ in 1u32..24 {
        board = step(&board);
    }
    assert_eq(String::of(&board).as_str(), String::of(&start).as_str());
}
```

```text
$ t test main.t
test board::a_blinker_blinks ... ok
test board::a_glider_comes_back_round ... ok

2 passed; 0 failed
```

`step` makes a `Board` itself, and so has to show the promise itself. It can, from the promise
of the board it was lent: a list as long as `board.cells` is as long as `board.width *
board.height`.

The second test is for the torus. A glider moves a cell down and a cell right every four
generations, so on a board six by six it has gone off two edges and come back to where it
started after twenty-four. `_` in the `for` is a name for what's never read.

The two kinds of checking have met in one function, and they're worth telling apart. That
`step` never reads a cell off the board is proved, for every board there is, and no test was
written for it. That `step` plays Life is tested, on two boards. The first kind is all a type
can say cheaply; the second is what the program is for. Chapter 7 is about saying more.

## The program

`main.t` can now be the whole program:

```rust,file=main.t
//! Life: reads a board, and prints it four generations on.

use alloc::string::String;

mod board;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let Some(mut now) = board::parse(text.as_str()) else {
        return out.line("life: that's no board");
    };
    for _ in 0u32..4 {
        now = board::step(&now);
    }
    out.put(&now)
}
```

```text
$ t main.t < glider.txt
......
......
...#..
....#.
..###.
......
```

From here the board is `board::parse` and `board::step`, and its inside is out of reach:
`now.width` or `now.cells` in `main.t` would be refused, as the fields aren't `pub`. That's
what lets the promise be kept. The checker asks for it wherever a board is made or a field of
one is changed, and those places are all in `board.t`.

A test can't see what a whole program prints, as it's handed no `Os`. For that there's a
*transcript*, a file named like the program with `.run` for `.t`, here `main.run`:

```text,file=main.run
A glider, four generations on: a cell down, and a cell to the right.

  $ life < glider.txt
  ......
  ......
  ...#..
  ....#.
  ..###.
  ......
```

A line that starts with two spaces and a `$` is a run of the program: its name, which can be
anything, then its arguments, and `<` with a file for it to read. The lines after it that start
with two spaces are what it should print. Everything else is for people. `t test` runs the
tests and then the transcript:

```text
$ t test main.t
test board::a_blinker_blinks ... ok
test board::a_glider_comes_back_round ... ok
test main.run:3: life < glider.txt ... ok

3 passed; 0 failed
```

`t test --bless main.t` writes into the transcript what the program prints now, which is how to
start one: write the runs, bless, and read what it wrote before believing it.

## The whole board

`main.t` is above, and this is `board.t`:

```rust,file=board.t
//! A board of Life: cells in rows, on a torus.

use alloc::list::List;
use alloc::string::String;
use core::fmt::{Display, Write};

/// `height` rows of `width` cells each, `true` for a live one.
#[derive(Discard)]
pub struct Board {
    width: usize,
    height: usize,
    cells: { c: List<bool> | c.len() == width * height },
}

impl Board {
    /// A board with no live cell, or `None` if it would have more cells
    /// than a `usize` counts.
    pub fn new(
        width: usize,
        height: usize,
    ) -> Option<{ b: Board | b.width() == width && b.height() == height }> {
        let cells = List::filled(checked_mul(width, height)?, false);
        Some(Board { width, height, cells })
    }

    /// How many cells are in a row.
    #[measure]
    pub fn width(&self) -> usize { self.width }

    /// How many rows there are.
    #[measure]
    pub fn height(&self) -> usize { self.height }

    /// Is the cell in column `x` of row `y` alive?
    pub fn alive(
        &self,
        x: { x: usize | x < self.width() },
        y: { y: usize | y < self.height() },
    ) -> bool { self.cells[y * self.width + x] }

    /// Makes the cell in column `x` of row `y` alive, or dead.
    pub fn set(
        &mut self,
        x: { x: usize | x < self.width() },
        y: { y: usize | y < self.height() },
        alive: bool,
    ) ensures self.width() == old(self.width()) && self.height() == old(self.height()) {
        self.cells[y * self.width + x] = alive;
    }
}

/// 1 for a live cell, and 0 for a dead one.
fn one(alive: bool) -> { n: u32 | n <= 1 } {
    if alive { 1 } else { 0 }
}

/// The place before `i` of `n` in a ring: the last, before the first.
fn before(n: usize, i: { i: usize | i < n }) -> { j: usize | j < n } {
    if i == 0 { n - 1 } else { i - 1 }
}

/// The place after `i` of `n` in a ring: the first, after the last.
fn after(n: usize, i: { i: usize | i < n }) -> { j: usize | j < n } {
    if i + 1 == n { 0 } else { i + 1 }
}

/// How many of the eight cells around one are alive.
fn neighbors(
    board: &Board,
    x: { x: usize | x < board.width() },
    y: { y: usize | y < board.height() },
) -> { n: u32 | n <= 8 } with {} {
    let (left, right) = (before(board.width(), x), after(board.width(), x));
    let (up, down) = (before(board.height(), y), after(board.height(), y));
    one(board.alive(left, up))
        + one(board.alive(x, up))
        + one(board.alive(right, up))
        + one(board.alive(left, y))
        + one(board.alive(right, y))
        + one(board.alive(left, down))
        + one(board.alive(x, down))
        + one(board.alive(right, down))
}

/// The board a text draws, a line for each row and `#` for a live cell,
/// or `None` if it has no lines, or they aren't all as long.
pub fn parse(text: &str) -> Option<Board> {
    let rows: List<&str> = text.lines().collect();
    let mut board = Board::new(rows.first()?.len(), rows.len())?;
    for y in 0..rows.len() {
        let row = rows[y].as_bytes();
        if row.len() != board.width() {
            return None;
        }
        for x in 0..row.len() {
            board.set(x, y, row[x] == b'#');
        }
    }
    Some(board)
}

impl Display for Board {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        for y in 0..self.height {
            for x in 0..self.width {
                w.put(if self.alive(x, y) { "#" } else { "." })?;
            }
            w.put("\n")?;
        }
        Ok(())
    }
}

/// The next generation of a board.
pub fn step(board: &Board) -> Board {
    let mut next = Board {
        width: board.width,
        height: board.height,
        cells: List::filled(board.cells.len(), false),
    };
    for y in 0..board.height() {
        for x in 0..board.width() {
            let n = neighbors(board, x, y);
            next.set(x, y, n == 3 || (n == 2 && board.alive(x, y)));
        }
    }
    next
}

#[test]
fn a_blinker_blinks() {
    let Some(upright) = parse(".....\n..#..\n..#..\n..#..\n.....\n") else { panic("no board") };
    let flat = step(&upright);
    assert_eq(String::of(&flat).as_str(), ".....\n.....\n.###.\n.....\n.....\n");
    assert_eq(String::of(&step(&flat)).as_str(), String::of(&upright).as_str());
}

#[test]
fn a_glider_comes_back_round() {
    let Some(start) = parse("......\n..#...\n...#..\n.###..\n......\n......\n") else {
        panic("no board")
    };
    let mut board = step(&start);
    for _ in 1u32..24 {
        board = step(&board);
    }
    assert_eq(String::of(&board).as_str(), String::of(&start).as_str());
}
```

## What this chapter used

- Structs, their fields and methods: [programs and types](../docs/reference.md#programs-and-types),
  in the reference.
- Refined types, in fields, parameters and results; measures, `ensures` and `old`:
  [refinements and indexing](../docs/reference.md#refinements-and-indexing), and of a field's
  promise, [field invariants](../docs/08.1-field-refinements.md).
- Modules, files and `pub`: [visibility and modules](../docs/reference.md#visibility-and-modules).
- Tests: [tests](../docs/31-tests.md). Transcripts: [transcripts](../docs/132-transcripts.md).

## Exercises

1. Add a line to `set` that makes the board a column wider, `self.width = self.width + 1;`.
   What does the checker say, and of which line? What would have gone wrong, and where, had it
   said nothing?
2. Take the `ensures` off `set`. Which functions are refused now? Neither of them changed.
3. Write `population`, the number of live cells of a board, and a test of it. Then give `main`
   a last line, `5 alive`, and bless the transcript.
4. `parse` takes every character but `#` for a dead cell. Make it give `None` for a board
   with anything in it but `#` and `.`, and add a run to the transcript that shows what `main`
   says then.
5. Make a board with edges: a cell off the board is dead, and a glider that reaches the side
   stops there. `before` and `after` no longer fit: what should stand in their place give back?
   One of the two tests should now fail. Which, and is it wrong?
