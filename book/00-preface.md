# T, a program a chapter

T is a small language for the kind of program C is for: one that runs fast, on little, with
nothing between it and the machine. It has no garbage collector and no runtime.

What's different is how much is settled before a program runs. T's checker doesn't only see
that the types fit. It proves that an index is inside its list, that a division isn't by zero,
that a sum fits the integer it's kept in, or else has the function say that it may stop the
program there. It knows which functions can reach a file, and which can't so much as
allocate. And where you care to say more, that a list stays sorted or a board keeps its
shape, it proves that too, or tells you why it can't.

This book is a way in, for someone who has programmed in anything. It doesn't assume Rust,
which T looks like, or C. If you know Rust, [appendix A](a-from-rust.md) is the short way.

## How it goes

Each chapter builds one small program, from a first try to the whole listing, and T's
features arrive as the program needs them. The first tries are often wrong, in the ways first
tries are, and what `t` says of them is printed as `t` says it. Those messages are most of
what there is to learn: a refusal in this book is always of a program that could really have
gone wrong, and the chapter says how.

1. [A table of powers](01-a-table-of-powers.md): integers that say how big they are, and
   arithmetic that's right or stops.
2. [Counting letters](02-counting-letters.md): arrays, and an index that's proved.
3. [Word frequencies](03-word-frequencies.md): strings, lists and maps, and who owns them.
4. [A calculator](04-a-calculator.md): types of your own, and errors as values.
5. [Life on a torus](05-life-on-a-torus.md): a type that keeps a promise, modules and tests.
6. [Search and sort](06-search-and-sort.md): loops, and what stays true round them.
7. [Proofs about numbers](07-proofs-about-numbers.md): functions that are theorems, and where
   the checker stops.
8. [A grep](08-a-grep.md): files, arguments, traits and closures, in a program that reaches
   only what it's handed.
9. [Many hands](09-many-hands.md): threads, and values that must be used up.
10. [Under the floor](10-under-the-floor.md): raw memory, C, and what's taken on trust.

Each chapter ends with exercises. Do some: reading a refusal is one thing, and getting past
one of your own is another.

## What you need

The command `t`, which the [README](../README.md#install) says how to install, and a C
compiler, as `t` compiles through C. Then a text editor and a terminal. In the book, a line
that starts with `$` is one you type, without the `$`, and the lines after it are what's
printed. Three dots on a line of their own stand for lines left out.

This edition was written with T 0.145; `t --version` says which you have. Every listing in
the book, and every line of every session, is run by T's own tests before a new version of
`t` goes out, so what's printed here is what `t` prints.

## What's not here

The book is a way in, and leaves a good deal out: numbers with a point, most of what T can do
with C, programs for a graphics card or for a machine with no operating system. Chapter 10
ends with [a list](10-under-the-floor.md#what-this-book-left-out) of where each is. The
[reference](../docs/reference.md) has the whole language, tersely; each feature's design
note, linked from it, says why it's the way it is.

Two appendices are for when you're writing a program of your own.
[Appendix B](b-what-t-said.md) lists every message in the book, for when `t` says one of them
to you. And [appendix D](d-the-library.md) is the library in brief, the functions a first
program wants, as the ten programs here used only what they needed.
