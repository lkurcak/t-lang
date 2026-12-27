[← Backlog](../BACKLOG.md)

# `t build` writes the program over its source

Found by the review of T of 27 Dec 2026, on 0.152.4.

`t build` names the program after the file, without its `.t`, and never looks at what's there. So each
of these replaces a source file with the program, says nothing, and exits 0:

```text
t build script                         a source with no `.t`
t build -o main.t main.t
t build -o tool/part.t tool/main.t     a module of the program
```

gcc and rustc both refuse the like. And from the directory above a program that has one of its own,
`t build tool/main.t` always fails, as the program would be `tool`: what's shown is the linker's
"cannot open output file tool: Is a directory".

## What was tried

[The patch](build-over-source/build.patch), 21 lines of `src/main.rs`, refuses both before it compiles
anything, exit 2, and says where to put it: "the program would be written over `script`, which it's made
of; say where it goes, with `-o`". It compares the paths as the system resolves them, so
`tool/../script`, or a link to the source, is caught too. Over a program that was built before, it
writes as today. Its test, in `tests/cli.rs`, fails without it.

It changes what `t` does, so it's a release.
