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
- Chapter 7, "What isn't checked": "T checks neither, yet", of a recursion that goes down and a
  loop that ends. Since 0.146.0 a function that says it `ends by n` is refused unless it does, so
  `absurd` can be shown refused, and the chapter's proofs should say it. Chapter 4's "What `with
  {}` promises, and what it doesn't" can say what does promise that a function gives its value.
- Chapter 7, "T has no way yet to call a function only for what it proves", and what `gauss`'s
  proof costs. Since 0.147.0 `by sum_to(n);` calls it for that and doesn't run it, and a lemma's
  own induction, `by even(n - 1);`, isn't run either. `sum_to` has to say that it `ends by n`.
- Appendix B, "A `String` asked what a `&str` knows", says what the message didn't. Since 0.147.1
  `t` says it itself, `text.as_str().trim()`, and of a `String` where a `&str` is wanted. It also
  says what's there for a name of Rust's that isn't (`HashMap`, `usize::MAX`, `a.min(b)`), so
  appendix A can lean on that for the ones it doesn't list.
- Chapter 3, "The commonest, first try", finds the word with the greatest
  count five times over, as "chapter 6 writes a sort. Without one, there's a
  way". Since 0.148.0 a slice and a list have `sort`, `sort_by` and
  `sort_by_key`. Chapter 6's own is there for its proofs, and its programs
  could go on with the library's; appendix D's list could be sorted.
- Chapter 9 has threads that share a count and a list of files, and none that waits for what
  another makes. Since 0.149.0 there's a `Condvar`, `more.wait(&jobs, |q| q.pop_front())`, and a
  thread that waits for a `Mutex` sleeps. Appendix D's "The rest of `os`" names the `Mutex` and
  the `Atomic` alone. And where all threads wait for each other, `t run --interp` stops and says
  where each does, which chapter 9 could show.
- Chapters 6 and 7 and appendix B count with a `while` where a `for`'s `invariant` needs its
  variable. A name for the iterator says it, and did before the book: `for i in it: 0..n invariant
  s <= it.start() * 1000`.
- Appendix D sends the reader to the library's files, which "are meant to be read". Since 0.150.0
  the site has a page for each module, and `t doc List::push` says what one thing is: appendix C
  has no word of `t doc`, and chapter 1 could show it where the reader first asks what `out.line`
  takes.
- Chapter 6 introduces slices with an index, `len()` and nothing else, and no chapter takes one apart
  by a pattern. Since 0.151.0 there's `[]`, `[first, .., last]` and `[first, rest @ ..]`, whose arm
  knows how long the slice is. A function that goes on with `rest` is a recursion that needs no
  arithmetic.
- Chapter 10's `bytes/lib.t` is the first library, and could show what an example is: since 0.152.0
  a code block in the doc comment of what's exported is a program that `t test` runs, with its
  `use`s. Appendix C's `t test` says nothing of them, and appendix D can send the reader to `t doc`,
  whose examples all run.
- Chapter 3's `main` counts down a `left` to print five words, and turns the map round with
  `by_count`. Since 0.153.0 there's `take(5)`, and with `sort_by` (0.148.0) neither is needed:
  the counts are lent and not used up, so how many there are can be asked for last. `add` can be
  `*counts.entry(word).or_insert(0) += 1`. Moves, which those two teach, need another place.
- Chapters 2, 3, 4, 5, 6, 8 and 9 hand a `String` over as `text.as_str()` and a list as
  `files.as_slice()`. Since 0.154.0 it's `tally(&text)`, so chapter 2 needn't explain `as_str()`, and
  chapter 3's "Until now `as_str()` passed without comment" can be of the `&`: a loan that looks like
  one. `as_str()` is left for a method of `str`'s, `text.as_str().trim()`, and an `assert_eq` with a
  literal.
