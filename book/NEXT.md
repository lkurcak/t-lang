# For the next edition

What a step has made out of date in the book, a line each: the passage, and what's better now.
The next edition takes them in and empties this (`CLAUDE.md`, The book).

- Chapter 9, "Lines, not printing": its grep leaves out chapter 8's `-v`, and hands each thread
  the pattern, a `&str`, as a thread lent chapter 8's `keep`, `threads.spawn(|| search_file(fs,
  path, &keep))`, stopped `t` 0.145.0. Since 0.145.1 it checks, so the grep can keep `keep`, and
  `-v` with it.
- Chapter 4, "What `with {}` promises, and what it doesn't", of a line of a hundred thousand `(`:
  "the system would end the program, whatever its types say". Since 0.145.3 a program that runs
  out of stack says so, `runtime error: stack overflow`, and ends with 1, so a session can show
  it, with `DEEPEST` out.
