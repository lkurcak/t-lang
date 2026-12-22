# 9. Many hands

Chapter 8's grep reads its files one after another, on a machine that could be reading a dozen
at once. This chapter's gives each file a *thread*: a part of the program that runs at the same
time as the rest. What it prints is the same:

```text,file=wood.txt
How much wood would a woodchuck chuck
if a woodchuck could chuck wood?
As much wood as a woodchuck would chuck
if a woodchuck could chuck wood.
```

```text,file=shells.txt
She sells sea shells
by the sea shore.
```

```text,finished
$ t hands.t could wood.txt shells.txt
wood.txt:if a woodchuck could chuck wood?
wood.txt:if a woodchuck could chuck wood.
$ t hands.t sea wood.txt shells.txt nothere.txt; echo "status $?"
shells.txt:She sells sea shells
shells.txt:by the sea shore.
grep: nothere.txt: not found (os error 2)
status 2
```

Threads are where programs go wrong in ways that tests don't find: two of them change one
thing at once, or one reads what another has already thrown away, and it happens one run in a
thousand. T rules those out before the program runs, and it needs little that's new to do it.
Lending, from chapter 3, does most of the work. The rest is one rule, which this chapter is
for: *some values must be used up*. A value of most types can be dropped when nobody wants it.
A thread's handle can't, and a good deal follows from that.

## Lines, not printing

To keep the threads in view, this grep is chapter 8's with two things left out, its input and
`-v`. And one thing changes. Two threads can't both be handed the one output to write on as
they please, so a search no longer prints. It gives back what it would have printed:

```rust,file=hands.t,part=use
//! grep, with a thread for each file.

use alloc::list::List;
use alloc::string::String;
use std::ExitCode;
use std::fs::Fs;
use std::io::Error;
use std::thread::Threads;
```

```rust,file=hands.t,part=search_file
/// The lines of the file at `path` that have `pattern` in them, each after
/// the path.
fn search_file(fs: &Fs, path: &str, pattern: &str) -> Result<String, Error> {
    let mut file = fs.open(path)?;
    let mut kept = String::new();
    let mut line = String::new();
    while file.read_line(&mut line)? {
        if line.as_str().contains(pattern) {
            kept.push_str(path);
            kept.push(':');
            kept.push_str(line.as_str());
            kept.push('\n');
        }
    }
    Ok(kept)
}
```

`push_str` adds a text to the end of a `String`, and `push` a character. By chapter 8's rule
this function has got smaller: it can read files, and can't write anywhere.

`main` is as before, but that the searching is somebody else's job. It asks `search_all` for
what each file came to, and prints that, in the files' order:

```rust,file=hands.t,part=main
fn main(os: std::Os) -> ExitCode {
    let mut out = os.stdout;
    let mut err = os.stderr;
    let mut words = os.args.iter();
    let Some(pattern) = words.next() else {
        let _ = err.line("usage: grep PATTERN FILE...");
        return ExitCode::new(2);
    };
    let files: List<&str> = words.collect();
    let results = search_all(&os.threads, &os.fs, files.as_slice(), pattern);
    let mut found = false;
    let mut failed = false;
    for (path, result) in files.iter().zip(results.into_iter()) {
        match result {
            Ok(kept) => {
                found = found || !kept.is_empty();
                let _ = out.put(&kept);
            },
            Err(e) => {
                let _ = err.line(&f"grep: {path}: {e}");
                failed = true;
            },
        }
    }
    if failed {
        ExitCode::new(2)
    } else if found {
        ExitCode::success()
    } else {
        ExitCode::failure()
    }
}
```

`a.zip(b)` goes through two iterators side by side, and gives their values in pairs: each
file's path with its result. `into_iter()` is the iterator that a `for` over a list would make,
which hands out the list's values themselves and uses the list up.

## A thread for each

Starting a thread is something a function has to be handed the right to, like opening a file:
`os.threads` is a `Threads`, and `threads.spawn(f)` starts a thread that runs the closure `f`.
So, a first try. Start one for each file:

```rust,file=hands.t,part=search_all
/// Searches each of `files` in a thread of its own, and gives back what
/// each came to, in their order.
fn search_all(
    threads: &Threads,
    fs: &Fs,
    files: &[&str],
    pattern: &str,
) -> List<Result<String, Error>> {
    let mut results = List::new();
    for path in files {
        threads.spawn(|| search_file(fs, path, pattern));
    }
    results
}
```

It's plainly not done: nothing is ever put in `results`. How does what a thread found get back
to the function that started it? The checker has stopped at the same place:

```text
$ t check hands.t
type error: this value is never used up, and its type, `JoinHandle<Result<String, Error>>`, isn't `Discard`
  --> hands.t:37:9
   |
37 |         threads.spawn(|| search_file(fs, path, pattern));
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
note: it's dropped here, at the end of the statement
  --> hands.t:37:57
   |
37 |         threads.spawn(|| search_file(fs, path, pattern));
   |                                                         ^
```

`spawn` gives something back, a `JoinHandle`, and the first try let it fall on the floor. For
most values that's fine. Since chapter 4 the types of this book have said `#[derive(Discard)]`,
which is the permission: a value of the type may be dropped. `JoinHandle` doesn't have it. A
handle has to be *used up*, and one thing uses it up: `handle.join()`, which waits for the
thread to end and gives back what its closure gave. That's the answer to both questions. The
handle is how a thread's result comes back, and the checker won't let it be forgotten.

So keep the handles, and when every thread is started, join each:

```rust,file=hands.t,part=search_all
/// Searches each of `files` in a thread of its own, and gives back what
/// each came to, in their order.
fn search_all(
    threads: &Threads,
    fs: &Fs,
    files: &[&str],
    pattern: &str,
) -> List<Result<String, Error>> {
    let mut hands = List::new();
    for path in files {
        hands.push(threads.spawn(|| search_file(fs, path, pattern)));
    }
    let mut results = List::new();
    for hand in hands {
        results.push(hand.join());
    }
    results
}
```

```text
$ t check hands.t
type error: `path` doesn't live long enough: it goes out of scope here while still borrowed
  --> hands.t:38:5
   |
38 |     }
   |     ^
note: `path` is borrowed here
  --> hands.t:37:53
   |
37 |         hands.push(threads.spawn(|| search_file(fs, path, pattern)));
   |                                                     ^^^^
note: `{for}` is dropped here, which may call a `discard` that uses what it borrows (see docs/20-destructors.md)
  --> hands.t:40:7
   |
40 |     for hand in hands {
   |       ^
```

This is chapter 3's refusal, and it has caught something that in another language would be one
of those bugs. A closure borrows the variables it uses. `path` is the loop's variable, new each
time round and gone at the `}` on line 38. The thread, though, is still running then, with a
reference to it, and would read a variable that's no longer there. (The third note is about the
second loop, where the handles are joined: that's how the checker knows the threads are still
alive after line 38.)

The closure should take `path` along, and not borrow it. That's `move`:

```rust,file=hands.t,part=search_all
/// Searches each of `files` in a thread of its own, and gives back what
/// each came to, in their order.
fn search_all(
    threads: &Threads,
    fs: &Fs,
    files: &[&str],
    pattern: &str,
) -> List<Result<String, Error>> {
    let mut hands = List::new();
    for path in files {
        hands.push(threads.spawn(move || search_file(fs, path, pattern)));
    }
    let mut results = List::new();
    for hand in hands {
        results.push(hand.join());
    }
    results
}
```

```text
$ t hands.t could wood.txt shells.txt
wood.txt:if a woodchuck could chuck wood?
wood.txt:if a woodchuck could chuck wood.
$ t hands.t sea wood.txt shells.txt nothere.txt; echo "status $?"
shells.txt:She sells sea shells
shells.txt:by the sea shore.
grep: nothere.txt: not found (os error 2)
status 2
```

A `move` closure owns what it uses: the values are moved into it, or copied if they can be.
`fs`, `path` and `pattern` are all references, and a reference is copied. So each thread has
its own three, to an `Fs`, a path and a pattern that are `main`'s and outlast every thread.

The threads all run at once, each reading its file. The second loop then waits for them in
order, the first file's first, which is why the output is in the files' order whichever thread
got done first.

## Why a thread may borrow

Look again at what each thread is holding: references into `main`. The `Fs` is in `main`'s
`os`, the paths are in its `files`, and the threads read them while `main` stands waiting
inside `search_all`. Nothing was copied for them, or counted.

That's safe only if every thread has ended before `main`'s variables go, and nothing in the
program text says so in so many words. The rule about handles says it. A thread can't outlast
its handle's `join`. The handle can't be dropped, so the `join` can't be left out. And the
handle's type says it mustn't live longer than what the closure borrowed, which is what the
last refusal was about. Put together: whatever a thread borrows is still there until the
thread is over.

The rule is kept on every way out of a function, which rules out more than forgetting. A `?`
between a `spawn` and its `join` is refused, as the early return it may take would drop the
handle. And a thread that panics doesn't leave its `join` waiting: a panic in any thread ends
the whole program, as a panic does anywhere.

The handle's type in full is `JoinHandle<'a, R>`. `R` is what the thread gives back. `'a` is a
*lifetime*, a name for how long something is lent, and it's there to say that the handle is
gone before that time is up. Every reference's type has one. T works them out nearly
everywhere, and you'll mostly meet them in a message, as "doesn't live long enough"; but a
struct that holds a reference has to name the lifetime, as `struct Text<'a> { rest: &'a str }`,
and `t` says so when it's missing. One lifetime has a name of its own, `'static`: for as long
as the program runs, which is how a text written in the program, or an argument, is lent.

Here is the general idea, and it's wider than threads. `#[derive(Discard)]` is a choice. A
type without it is a promise that can't be walked away from: whoever has a value of it has to
hand it to something that takes it. A file that closes itself when it's dropped, as chapter
8's did, is one answer to "what if they forget?". A type that can't be dropped is the other,
for when forgetting should be an error. Chapter 4's `Error` would have been one, had it not
said `Discard`: an error that has to be looked at.

## What may cross

Two more traits do the rest of the work, and they're in `spawn`'s signature.

A value that's handed to another thread must be `Send`: the closure, on its way in, and its
result, on the way out. A value that two threads may look at through references at the same
time must be `Sync`. Numbers and strings and lists of them are both. A reference to something
`Sync` is `Send`, which is how these closures, full of references, could go.

A type of your own is neither until it says so, with `#[derive(Send, Sync)]`, and the checker
allows that if its fields are. A few types aren't and can't be: chapter 10 has a pointer to raw
memory, which nothing is known about.

So the threads here could share everything they needed, and it was all for reading. For
writing, lending already has the rule.

## A count, shared

Two threads that each add 1 to a number a thousand times:

```rust,file=count.t
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut n = 0u32;
    let a = os.threads.spawn(|| {
        for _ in 0u32..1000 {
            n += 1;
        }
    });
    let b = os.threads.spawn(|| {
        for _ in 0u32..1000 {
            n += 1;
        }
    });
    a.join();
    b.join();
    out.line(&n)
}
```

```text
$ t check count.t
type error: cannot borrow `n` as mutable more than once at a time: `n` is already mutably borrowed
  --> count.t:11:13
   |
11 |             n += 1;
   |             ^
note: `n` is mutably borrowed here
 --> count.t:6:13
  |
6 |             n += 1;
  |             ^
```

Chapter 3 again: one thing can be lent to be changed once at a time. There, the rule kept a
list from being changed while a loop went through it. Here it's the first thread's closure
that has `n`, and the second can't. In a language without the rule this program runs, and
prints 2000 on most days. `n += 1` is three steps, read, add, write, and two threads that take
them at once lose a count.

What lets two threads change one thing is a `Mutex`: a value with a lock around it.

```rust,file=count.t
use core::sync::Mutex;

/// Adds 1 to what `n` guards, a thousand times.
fn count(n: &Mutex<u32>) {
    for _ in 0u32..1000 {
        n.lock(|n| *n += 1);
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let n = Mutex::new(0u32);
    let a = os.threads.spawn(|| count(&n));
    let b = os.threads.spawn(|| count(&n));
    a.join();
    b.join();
    out.line(&n.into_inner())
}
```

```text
$ t count.t
2000
```

`Mutex::new(0u32)` is a `u32` that can be reached in one way: `n.lock(f)` waits until no other
thread is inside, calls the closure `f` with the number lent to it to change, and opens the
lock again when `f` returns. Only one thread at a time is in there, so the three steps are
never taken by two at once.

`lock` takes `&self`, a plain shared reference. That's the point of it: both threads hold a
`&Mutex<u32>`, which is allowed, as a `Mutex` is `Sync`. The one-at-a-time that lending asks
for is kept by the lock as the program runs, where the checker can't keep it before.

There's nothing to forget here either. The number can't be touched without the lock, as it's
inside; and the lock can't be left shut, as it opens when the closure ends. When both threads
are joined, `into_inner()` uses the mutex up and gives the number back.

A lock is for when the change is more than one step. For one number, changed in one step,
there's something lighter, an `Atomic`: a number that the machine itself adds to all at once.

```rust,file=atomic.t
use core::sync::Atomic;

/// Adds 1 to `n`, a thousand times.
fn count(n: &Atomic<u32>) {
    for _ in 0u32..1000 {
        n.fetch_add(1);
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let n = Atomic::new(0u32);
    let a = os.threads.spawn(|| count(&n));
    let b = os.threads.spawn(|| count(&n));
    a.join();
    b.join();
    out.line(&n.load())
}
```

```text
$ t atomic.t
2000
```

`fetch_add(1)` adds 1, and gives back what was there before. `load()` reads the number and
`store(v)` writes it. Like a `Mutex`, an `Atomic` is changed through a plain `&`.

## The whole program

```rust,file=hands.t
//! grep, with a thread for each file.

use alloc::list::List;
use alloc::string::String;
use std::ExitCode;
use std::fs::Fs;
use std::io::Error;
use std::thread::Threads;

/// The lines of the file at `path` that have `pattern` in them, each after
/// the path.
fn search_file(fs: &Fs, path: &str, pattern: &str) -> Result<String, Error> {
    let mut file = fs.open(path)?;
    let mut kept = String::new();
    let mut line = String::new();
    while file.read_line(&mut line)? {
        if line.as_str().contains(pattern) {
            kept.push_str(path);
            kept.push(':');
            kept.push_str(line.as_str());
            kept.push('\n');
        }
    }
    Ok(kept)
}

/// Searches each of `files` in a thread of its own, and gives back what
/// each came to, in their order.
fn search_all(
    threads: &Threads,
    fs: &Fs,
    files: &[&str],
    pattern: &str,
) -> List<Result<String, Error>> {
    let mut hands = List::new();
    for path in files {
        hands.push(threads.spawn(move || search_file(fs, path, pattern)));
    }
    let mut results = List::new();
    for hand in hands {
        results.push(hand.join());
    }
    results
}

fn main(os: std::Os) -> ExitCode {
    let mut out = os.stdout;
    let mut err = os.stderr;
    let mut words = os.args.iter();
    let Some(pattern) = words.next() else {
        let _ = err.line("usage: grep PATTERN FILE...");
        return ExitCode::new(2);
    };
    let files: List<&str> = words.collect();
    let results = search_all(&os.threads, &os.fs, files.as_slice(), pattern);
    let mut found = false;
    let mut failed = false;
    for (path, result) in files.iter().zip(results.into_iter()) {
        match result {
            Ok(kept) => {
                found = found || !kept.is_empty();
                let _ = out.put(&kept);
            },
            Err(e) => {
                let _ = err.line(&f"grep: {path}: {e}");
                failed = true;
            },
        }
    }
    if failed {
        ExitCode::new(2)
    } else if found {
        ExitCode::success()
    } else {
        ExitCode::failure()
    }
}
```

## What this chapter used

- Threads, handles, and why a thread may borrow: [threads](../docs/41-threads.md), and
  [`std/thread.t`](../std/thread.t).
- `Send`, `Sync`, `Mutex` and the atomics beside it: [`core/sync.t`](../core/sync.t).
- `Discard`, and values that must be used up: [ownership and
  borrowing](../docs/reference.md#ownership-and-borrowing), in the reference.
- Closures, `move`, and what each kind captures: [closures and generic
  bounds](../docs/reference.md#closures-and-generic-bounds).

## Exercises

1. In `search_all`, join only the first handle, with `hands.pop()`. What does the checker say
   of the rest?
2. Put `-v` back: hand `search_file` an `invert: bool`. What has to change in `search_all`, and
   why does a `bool` cross to a thread with nothing said?
3. Have each thread give back a struct of your own, `Kept`, with the lines and how many there
   were, in place of the `String`. `t` will ask for two things of it, the second where
   `main`'s `for` is done with the results. Which, and why each?
4. A thread for every file is right for three files and wrong for ten thousand.
   `threads.available()` is how many threads the machine runs at once. Start that many, and
   have each take the next file that nobody has taken: the number of the next one is a
   `Mutex<usize>` that they share.
5. Write a type that must be used up: a `Ticket` with a number, no `Discard`, and a function
   `redeem(self) -> u32` that takes it apart with `let Ticket { number } = self;`. Make one in
   `main` and don't redeem it. Then redeem it twice.
6. Print each file's lines as soon as its thread has them, and not when `main` gets round to
   it: share the output, in a `Mutex<Stdout>`. What has become of the order of the files, and
   why are each file's lines still together?
