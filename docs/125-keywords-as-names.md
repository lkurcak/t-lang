# Step 125: keywords that are ordinary words, as names

Code: `lexer::WORDS` (`src/lexer.rs`), the words the lexer now makes
names; `Parser::at_word`, `at_vis` and `param_named` (`src/parser.rs`),
which read one as a keyword where the parser looks for it.

T has keywords Rust doesn't: `with`, `ensures`, `invariant`, `law`,
`effect`, `sealed`, `unsized` and `export`. Each is an ordinary English
word, and a program wants them as names. Porting `t fmt`'s Rust to T,
t-fmt renamed a function `invariant`, one `effect`, a method `Lit::with`,
a variable `sealed` and a parameter `ensures`, each a syntax error far
from where it was declared; t-libs' `Adam::with(rate, ..)` said only
"expected `;` or `}`, found `::`", and became `Adam::tuned`. Step 100
made the message say "`sealed` is a keyword". Now each of them is a name
wherever a name can be:

```rust
mod sealed {
    pub fn with(effect: u8, law: u8) -> u8 with {} {
        if effect < 100 && law < 100 { effect + law } else { 0 }
    }
}

#[derive(Copy, Discard)]
struct Rates { ensures: u8, export: u8 }

impl Rates {
    fn with(ensures: u8) -> Rates with {} { Rates { ensures, export: 2 } }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&sealed::with(1, 2))?; // expect: 3
    let r = Rates::with(4);
    out.line(&r.export)?; // expect: 2
    let mut invariant = 0u8;
    while invariant < r.ensures invariant invariant <= r.ensures {
        invariant += 1;
    }
    out.line(&invariant)?; // expect: 4
    Ok(())
}
```

`while invariant < r.ensures invariant invariant <= r.ensures` is a loop
whose condition is `invariant < r.ensures` and whose invariant is
`invariant <= r.ensures`: after an expression no name can come, so the
second `invariant` is the keyword.

## Which words

T's own keywords, the ones Rust doesn't have, and `unless`, which
already was a name. Rust's keywords, `type`, `match`, `where`, `fn`, are
reserved everywhere, as a Rust programmer expects; one where a name
would be still says "`type` is a keyword, so it can't be a name". The
lexer makes T's own words names, `Tok::Ident`, and the parser asks for
the word where it's a keyword:

| Word | The keyword where |
|---|---|
| `sealed` | it starts an item: `sealed trait` |
| `law` | it starts a trait's member: `law fn` |
| `effect` | it starts a trait's or an impl's member, `effect e;`; or a parameter of generics, unless `,`, `>`, `:` or `=` follows |
| `unsized` | it starts a parameter of generics, unless `,`, `>`, `:` or `=` follows |
| `with` | it follows a function's signature, a function type's or an `Fn` bound's |
| `ensures` | it follows a function's signature; or a `,` in its `where`, unless `:`, `<` or `::` follows |
| `invariant` | it follows a loop's head |
| `ends` | it follows a function's signature and effects, or a loop's head and `invariant`s (step 138) |
| `by` | it follows an `ends`; or it starts a statement, followed by a name, `crate` or `super` (step 139) |
| `export` | it's where a visibility can be, followed by a name or an item's keyword (`fn`, `struct`, ..) |
| `unless` | it follows an effect |

So `fn with(with: u8) -> u8 with panic`, `struct S { export: u8 }`
beside `struct S { export export: u8 }`, `fn f<effect: Copy>(e: effect)`
and `let unsized = 3` all parse. A variant can't be one, as a variant's
name starts with an uppercase letter.

In a function, `export` before an item's keyword is still the error it
was, "what's in a function can't be `export`", and elsewhere there it's
a name. `sealed` before anything but `trait` still says only a trait
can be sealed: no name can start an item, so it's the keyword there.

## Why it's sound

This is syntax: what a program means is decided after it's parsed, as
before, and only which programs parse changes.

- **P1 (a program that parsed means what it meant).** Before this step
  the words were never names, so in a program that parsed each was where
  its keyword was. At each of those places the parser asks for the word
  before it reads a name, and where it looks at the token after it, that
  token is one the keyword has after it: a name or an item's keyword
  after `export`, and after `effect` or `unsized` in generics a name,
  never `,`, `>`, `:` or `=`. After `ensures`, an expression, which can't
  start with `:`, `<` or `::` (a path that has `::` starts with a name).
  So it parses to the same tree. Formatting every program in the
  repository with 0.132.4's `t fmt` and this one's gives the same files,
  825 of them changed by both.
- **P2 (each word is a name wherever a name can be).** The parser reads
  every name by `Parser::ident`, which takes any `Tok::Ident`, and a word
  is one. It's a keyword only where the table says, and none of those is
  a place a name can be: no name starts an item or a member; after a
  signature only `{`, `;`, `with`, `where` or `ensures` can come, and
  after a loop's head only `{`. A parameter's name is followed by `,`,
  `>`, `:` or `=`; a type in a `where` that's named `ensures` by `:`,
  `<` or `::`; and a field or variant named `export`, or an expression
  that starts with it, never by a name or an item's keyword.

The tests are `names_that_are_keywords_change_nothing` (`tests/fmt.rs`),
which writes every name of every program in the repository that starts
with a lowercase letter (but `self` and `_`) as one of the words, the same
word for all, and checks the program parses to the tree it does with an
ordinary name for all: `fn with(with: with) -> with with with` is a
function `with` that says `with with`; and `tests/t/keywords_as_names.t`,
with each word as a module, a function, an associated function, a
method, a field, a type, a type parameter, an effect parameter, a
variable, a loop's variable and in a closure, a condition and what a
function ensures. The names that start with an uppercase letter, a
`where`'s type named `ensures` and the generics' are there, as the first
test's renaming doesn't make them. `err_sealed_not_trait.t`,
`err_law_not_fn.t`, `err_export_variant.t` and `err_export_in_fn_word.t`
show the keywords still read where nothing else can be; `err_keyword_as_name.t`
and `err_keyword_as_fn_name.t` the message for Rust's.

The tree-sitter grammar (`editors/tree-sitter-t`) reads them as T does.
Its lexer makes a word the keyword's token wherever some rule could take
the keyword next, which is more places than T's: at the start of a
statement, as an item there may be `export`ed; or after `return`, which
may end an expression a condition `ensures` follows. So wherever a name
can be, the grammar takes each word's token as a name too, aliased to
`identifier`, as tree-sitter's grammar for JavaScript does for `get` and
`async`. `reads_keywords_as_names_where_t_does` (`tests/tree_sitter.rs`)
renames every program as the first test does and checks each renamed
name is a name's node, not the keyword's; on the grammar before this step
over four thousand failed.

## What it doesn't do

- **New syntax can't start with one of the words where a name can be.**
  An `invariant p;` statement in a function's body, say, would be read
  as the variable `invariant`. A keyword Rust has, or a mark, `#[..]`,
  would have to say it. (`by f(x);`, since step 139, is one that starts with
  a word where a name can be: it asks for a name after it, which no name has.
  `invariant p;` could do the same, but not `invariant (p);`.)
- **No raw names, Rust's `r#type`.** Rust's keywords stay keywords; a
  field that would be `type` is `kind` or `ty`, as in Rust.

## Decisions

- **D1 (the owner's): all of T's own keywords, not only the six that bit.**
  The backlog named `with`, `ensures`, `invariant`, `law`, `effect` and
  `sealed`; `export` and `unsized` are the same kind, T's and not Rust's,
  and a function `export` is as natural. One rule to remember: Rust's
  keywords are reserved, T's own are names.
- **D2 (Claude's): the lexer makes them names, and the parser asks for
  each where it's a keyword,** as it did for `unless`. The other way, a
  keyword token that every place reading a name also takes, would leave
  a place that forgot one silently refusing it; here a keyword position
  that forgot one breaks programs that use the keyword, and every test
  shows it.
- **D3 (Claude's): where one token decides, the next one decides.**
  `effect` before a name in generics is the keyword, and before `,` or
  `:` a parameter named `effect`; `export` before a name is a visibility,
  and before a `:` a field. Nothing needs more than one token of looking
  ahead.

## Exercises

1. Why can't a variant be named `export`, though a field can?
2. `fn f() where T: Show, ensures: Show {}` and `fn f() where T: Show,
   ensures x > 0 {}`: what tells the parser which is which, and why
   couldn't the predicate start with `:`?
3. `loop invariant invariant { .. }`: which of the two words is a name?
   What would `loop invariant { .. } { .. }` be?
4. Suppose a later step wants `effect` blocks in expressions, `effect {
   .. }`. What program that parses today would it change? What could it
   be spelled instead?

## Reading

- The Rust Reference, *Keywords*: strict, reserved and weak keywords;
  `union`, `macro_rules` and `'static` are Rust's words that are keywords
  only in one place, as T's own now are.
- C#'s contextual keywords (`var`, `async`, `where`, `value`), added over
  its versions without breaking programs that used them as names: the
  reason a language that grows adds them this way.
