# Semantic analysis and LSP snapshots

`check_source` and `check_files` return `Checked`: sources, warnings,
semantic information (including what checking learned before an error),
and either the first error or a `CheckedProgram`. The first error holds
the errors found after it in `more`: checking goes on past a proof that
fails, so each failed proof is reported, and the language server shows
each. Analysis includes type,
effect, refinement and borrow checking, along with the warning passes.
It leaves nested functions, local types and generics in the checked AST.

A `CheckedProgram` pairs that AST with its own semantic information. Its
`program()` and `info()` methods borrow them without permitting mutation.
`lower()` lifts and monomorphises it into `mono::Executable`, which the
interpreter accepts. The passes can also be called explicitly:
`lift::lift` accepts a `CheckedProgram` and returns `lift::Lifted`;
`mono::monomorphise` accepts that lifted program and returns an executable.
The wrappers prevent skipping a pass or mixing a program with another
program's checker information. Lowering preserves the analysis for reuse.

`t check` and the language server stop at analysis. Execution and `t mono`
lower only successful analyses. Renaming reuses the checked AST, but still
checks the proposed renamed program, as `t check` does, to reject capture
and other changes in meaning.

The language server caches analyses by program root and root discovery by
open document. Each snapshot records the inputs it actually read:

- The root and loaded module files, including reads that failed.
- Open documents' text, URIs and versions; an overlay takes precedence
  over the disk.
- Closed files' contents and canonical paths. Contents are compared on
  validation, so equal sizes or unchanged timestamps cannot hide edits.
- Candidate ancestor `main.t` files considered during root discovery,
  including missing candidates and modules read to decide membership.

Repeated requests validate those inputs and reuse the same analysis. A
changed input triggers full semantic rechecking; there is no fine-grained
incremental checking. Watch notifications and saves refresh diagnostics,
and requests also poll dependencies, so correctness does not depend on a
client watching disk files. Closing an overlay restores the file on disk.
Every open document's program is resolved before stale diagnostics are
cleared, so detaching or attaching a module cannot erase its new program's
diagnostics. Cached programs with no open documents are released.

A check of a big program takes longer than a key. So the server reads every
message that's waiting before it checks anything, and a change is only noted
as it's read: what's open is checked for a request that needs it, or once
nothing has come for 5 ms (`serve` in `src/lsp.rs`). Typing 20 characters into
t-fmt's `main.t` in 1.9 s, a check of 0.9 s each, had the last checked after
17 to 21 s, and each of the 20; it's checked after 1.0 to 1.2 s now, and three
of them are. The changes of several files, as a rename's, are checked together,
not each with the others still to come.

Editors ask for hints, and some for more, after each change, so to check the
text each request was made of would be to check each change. A request for
hints whose file has a change waiting is put behind the last of them, and gets
the newest text's. Any other that takes a check is of a place in the text as it
was, where the new text may have something else, to rename, say: it's answered
if that text has been checked already, and otherwise with the error
`ContentModified`. LSP would have a server answer of the older text, a check
for each, and not send this for a change that's only waiting; Neovim shows
nothing for it, and VS Code's client takes it for an empty answer. Formatting
and the outline are of the text alone, and wait for no check.

A panic while a program is checked is caught, and shown at the top of each of
its files that's open; the analysis is kept like any other, so it isn't
checked again till something changes. A panic at a request is that request's
error. A stack that overflows still ends the server.

Library navigation uses read-only copies of the binary's embedded T sources
in `t`'s cache, `sources/<hash of them>/`, beside the checkouts of
`docs/27-git-dependencies.md`, or, if it can't write there, in a temporary
directory of the server's own. The servers of one build share them, and each
puts back, whole, what isn't there or has changed. So what an editor has open
of them is still a library's in the next server it starts. Another build's,
open from before an upgrade, are a library's too, not a program of the user's,
but all that's said of one is its outline, as its text may differ from this
build's. Before 0.154.4, each server had copies of its own, never removed, and
showed errors in those of the last. The compiler keeps its
`<core>`, `<alloc>` and `<std>` source identities and spans; only the editor
URIs map to the copies. No paths or text from a compiler checkout are used,
and no wrappers or newline conversions change offsets. Definition and
type-definition results include these files; workspace edits and program
references exclude them.

Opening a library copy does not discover a program root or add disk inputs
to a program snapshot. All library buffers share a separate cached analysis
of an empty valid program, which reuses the already checked libraries.
Their text comes from the binary even if an editor sends an altered overlay.
Library buffers publish no diagnostics, offer no formatting or code actions,
and do not invalidate program analyses. The copies stay after the server
stops, as the checkouts beside them do.

## Repeated-request measurement

Build both revisions with the same profile, then run
`python3 scripts/bench_lsp.py <path-to-t>` for each binary. The script
generates nine files with 105 functions, including generic helpers and
calls across modules. It opens the root and warms hover, hints and
references, then times five batches of 60 sequential requests, cycling
through those three methods. Initialization and the first analysis are outside the samples;
stdio, dependency validation and response generation are included.

Measured on macOS ARM64 with Rust 1.99.1 and unoptimised `cargo build`
binaries, comparing commit `5fb02cc` with this change:

| | Before | After |
|---|---:|---:|
| Median batch time (60 requests) | 10.317 s | 0.394 s |
| Median batch time per request | 171.95 ms | 6.56 ms |
| Checks during the 300 measured requests | 300 | 0 |
| Lowerings during the 300 measured requests | 300 | 0 |

That is about 26 times faster for this workload. Timing is informational;
tests assert reuse and invalidation, without wall-clock thresholds.

Before this change each measured request checked, lifted and
monomorphised the program again: 300 checks and 300 lowerings for the
measured requests. With snapshots those requests perform no semantic
checks or lowerings. The cache regression tests assert that requests and
different open files share the same analysis, including failed analyses,
and that changed inputs replace it.
