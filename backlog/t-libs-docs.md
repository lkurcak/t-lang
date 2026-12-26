[← Backlog](../BACKLOG.md)

# t-libs' docs behind its code

Found by the review of t-libs, 18 Dec 2026, each checked against the code or a run of `t`
0.143.0.

## README

- The GPU section's last paragraph says what t-libs#112 found false, and `cuda/lib.t`'s own doc
  now says otherwise:
  - "Nothing in it is `unsafe` to use": `Module::load_ptx` is `with unsafe`.
  - "A launch checks its arguments against the kernel's parameters, how many and how big": a
    kernel of T's is also checked by what each parameter is (`core::gpu::Param`).
  - "A wrong index reads or writes another buffer, never the host": PTX written by hand can reach
    the host's memory where the driver lets it (HMM), which is why loading it is `unsafe`.

  The list above it says only that a `Module` is "loaded from PTX". It doesn't say that `load`
  takes a package's `core::gpu::ptx()` and `load_ptx` PTX written by hand.
- The grid's list of methods leaves out `row`, `row_mut`, `cells_mut`, `from_cells` and
  `into_cells`.
- "`mul` (`a b`), `mul_tn` (`aᵀ b`), `mul_nt` (`a bᵀ`) and their `_add`s": `mul_nt` has none.
- "Its searches keep their queue in alloc's `Deque`": only `shortest_path` does. `breadth_first`
  and `topo_order` keep theirs in the list they give.

## Comments

- `nn/lib.t`'s module doc names a model's type `Seq<f32, Linear<f32>, Seq<f32, Relu<f32>,
  Linear<f32>>>`, with the parameter for its numbers that t-libs#135 took out of `Seq`.

## FRICTION.md

- "Formatting a panic's message — gap": `core::panic::panic_with(&f"..")` panics with a formatted
  message and allocates nothing, and it was there before the entry was written (step 31).
  `nn/tests/lib.t` still writes `panic(alloc::string::String::of(&f"..").as_str())` twice.
- "A local's facts in a `for` loop — unsure" says `for` takes no `invariant`. `for x in xs.iter()
  invariant ..` checks.
- "A trait can't take a lifetime" names `nn_gpu`'s `Seq<M, A: Layer<Batch = M>, ..>`, whose `M`
  t-libs#135 took out.
- "`with` is a keyword" says `Adam::tuned` keeps its name "as t-maze calls it". t-maze calls
  `Adam::new`, and has never called `tuned`.

## `.gitignore`

- It lists `tests/actual.txt`, which nothing has written since t-libs#4 replaced the hash map's
  demo with `t test`.

## Since: found by the review of 26 Dec 2026

- `CLAUDE.md`: "Their tests need `libcuda` and a GPU" is about `cuda` and `nn_gpu`, but `regex`,
  t-grep and `memchr` were put in before it, so it reads as theirs.
- `CLAUDE.md`'s last point, that `git` over ssh doesn't work and what to pass it instead: `origin`
  is HTTPS, and plain `git push` works.
- `regex/literal.t`'s doc says literals are looked for "before the VM is run". Since t-libs#157
  it's the lazy DFA they mostly save.
- `regex/lib.t` and the README say a `Cache`'s states take up to 4 MB. Each of its two DFAs' do, as
  `Cache::new` says.
