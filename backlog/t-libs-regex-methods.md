[← Backlog](../BACKLOG.md)

# `Regex::find` makes two DFAs it never uses

Found by the review of t-libs, 26 Dec 2026.

`Regex`'s own `is_match`, `find` and `find_at` search with the VM, "as a DFA made for one search
costs more than it saves". But each hands the VM a `Cache::new()`, which holds two `Dfa`s, over 4 KB
of arrays each, filled in at every call. Of 31 bytes, 200,000 times, `--release`:

| pattern | `Regex::find` | with the lists alone | `Cache::find_at` |
|---|---:|---:|---:|
| `Checker` | 373 ns | 44 | 16 |
| `[0-9]+` | 566 | 243 | 25 |
| `fn [a-z_]+\(` | 871 | 505 | 40 |

The middle column was tried in a copy, and the 17 tests pass: the VM's six lists in a struct of
their own, `Lists`, which `vm::search` takes, and a `Cache` holds one beside its DFAs. t-grep keeps
a `Cache`, so it gains nothing; the README's first example does.

It also undoes a knot: `vm.t` holds the `Cache` and so imports `dfa`, which imports `vm`. With the
`Cache` in `dfa.t`, or a file of its own, `vm` needs nothing of `dfa`. What else is there twice:

- `is_word`, the same function in `vm.t` and `dfa.t`;
- the default capacity, `4194304` in `Cache::new` and `FULL` in `dfa.t`, which only `Dfa::none`
  reads, for a DFA that `renew` always replaces;
- "if the pattern is its needles, the first found is the match", in `vm::search`, `dfa::find` and
  `dfa::is_match`.
