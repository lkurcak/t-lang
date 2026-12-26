[← Backlog](../BACKLOG.md)

# What t-libs' `regex` reads otherwise than Rust's

Found by the review of t-libs, 26 Dec 2026, each run through `regex/tests/differential`'s two
drivers, `t` 0.152.0 and Rust's `regex` 1.13.2. `regex/lib.t` says "the syntax is Rust's `regex`'s,
less some of it", so what isn't here should be an `Error`. `differential.py` can't see any of this:
it writes each pattern from a tree, and writes none of these.

## Taken, and something else

| pattern | Rust's | here |
|---|---|---|
| `\<foo\>` | `foo` as a word (since 1.10; GNU grep's too) | the chars `<foo>` |
| `[a-z&&b]` | `b`: both classes' | `a` to `z`, and `&` |
| `[a-z--b]` | `a` to `z` but `b` | `a` to `z`, and `-` to `b` |
| `[ab~~bc]` | `a` or `c`: one class's alone | `a`, `b`, `c` and `~` |

So `tgrep '\<foo\>'` prints no line of `foo bar`, where ripgrep and GNU grep print it, and says
nothing. `escape` in `regex/parse.t` takes any ASCII that isn't a letter or digit for itself.
`lib.t` says there's no `&&`, but the parser doesn't refuse it.

- In a class, `&&`, `--` and `~~` are an error, as a nested `[` is already.
- `\<` and `\>` are Rust's `\b{start}` and `\b{end}`, two more `Look`s, which swap in the reversed
  program as `^` and `$` do. The half boundaries that `-w` waits for (on the backlog) are the same
  work, so do them together, or make these two an error until then.

## Refused, and Rust's takes it

- `a**`, `a+*`, `a???` and `a{2}{3}`. The comment in `repeat` says "Rust's regex refuses it, and so
  does this", which is false. Either take them, as a repeat of a repeat, counted against `DEEPEST`,
  as nothing else bounds how deep they'd nest; or say it's one of the things left out.
- `\ `, a space escaped, though `lib.t` says any ASCII but a letter or digit may be.
- `\A` and `\z`, which are `^` and `$` here, and spaces in a count, `a{2, 3}`.

## Taken, and Rust's refuses it

`(?i)*`, `(?)`, `(?-)a`, `(?ii)a` and `(?i-i)a`. Harmless, but each is a slip Rust's would point to.

## After

`regex/tests/lib.t` has a line for each, `lib.t`'s doc and the README's "The syntax is" say the
same, and so does t-grep's "Where it isn't ripgrep".
