# Step 114: kernels in T, on the GPU

Code: `#[kernel]` in `Parser::head` (`src/parser.rs`); its rules in
`src/check/kernels.rs`; `core::gpu::ptx` and `Ptx` in `core/gpu.t`,
lowered in `Builder::gpu_ptx` (`src/borrowck/build.rs`) to `Const::Ptx`;
a package's PTX in `src/gpu.rs`, from `mono::kernels`, `cgen::emit_kernels`
(the entries in `Gen::kernel_entries`, the GPU's platform in `DEVICE`) and
`cgen::compile_ptx`, and what its kernels take in `gpu::params`.

Step 113 gave t-libs' `cuda` buffers of the GPU's memory and safe
launches, of PTX written by hand: 40 lines of it for a matrix product
that adds as `matrix::mul` does. This step writes the kernel in T:

```rust
use core::num::{checked_add, checked_mul};

/// Element `i` of `a b`, `a` `m` by `k` and `b` `k` by `n`, row by row,
/// added as `matrix::mul` adds: `kk` from 0 up, each product and each sum
/// rounded on its own. Past a row of `a` or a column of `b`, it leaves `c`
/// as it is.
#[kernel]
fn product(i: usize, c: &mut f32, a: &[f32], b: &[f32], k: usize, n: usize) with {} {
    if n == 0 {
        return;
    }
    let (row, col) = (i / n, i % n);
    let Some(first) = checked_mul(row, k) else {
        return;
    };
    if first > a.len() || a.len() - first < k {
        return;
    }
    let mut s = 0.0f32;
    let mut at = col;
    for kk in 0..k {
        if at >= b.len() {
            return;
        }
        s = s + a[first + kk] * b[at];
        let Some(next) = checked_add(at, n) else {
            return;
        };
        at = next;
    }
    *c = s;
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // [1 2; 3 4] [5 6; 7 8], as a loop runs the kernel on the CPU.
    let (a, b) = ([1.0f32, 2.0, 3.0, 4.0], [5.0f32, 6.0, 7.0, 8.0]);
    let mut c = [0.0f32; 4];
    for i in 0..4 {
        product(i, &mut c[i], a.as_slice(), b.as_slice(), 2, 2);
    }
    out.line(&f"{c:?}") // expect: [19.0, 22.0, 43.0, 50.0]
}
```

and launches it with a thread for each element of `c`:

```text
let module = Module::load(&ctx, core::gpu::ptx())?;  // this package's kernels
let product = module.function(c"product")?;
product.run(m * n, &[gc.write(), ga.read(), gb.read(), Arg::of(&k), Arg::of(&n)])?;
gc.copy_to(c.as_mut_slice())?;
```

which gives `matrix::mul`'s bits, at the five shapes step 113's PTX was
tested at, on an RTX 5070. So do T's `exp`, `ln`, `sin`, `cos`, `tanh`,
`cbrt`, `atan` and `pow`, of `f32`s and of `f64`s: the GPU runs core's own,
compiled for it as for the CPU, not CUDA's approximate ones.

## A kernel

A `#[kernel]` is a function of a module's, an ordinary one: the program
can call it, and a test can, and on the CPU a loop over the indices runs
it as the GPU does. What makes it a kernel is its signature, which says
what each thread is given:

| Parameter | What a thread is given |
|---|---|
| `i: usize`, first | its index: `0`, `1`, ... up to how many run |
| `o: &mut T` | its own element of a buffer, to write: element `i` |
| `x: &T` | its own element of a buffer, to read |
| `b: &[T]` | a whole buffer, which every thread reads |
| `v: T` | a value, the same for every thread |

Each `T` is `Plain` (docs/113-plain.md): an integer, a float, or an array
of them, as the launch passes bytes. And:

- It writes, so it takes at least one `&mut T`: what it writes there is
  all it does, and the shortest buffer it's given an element of says how
  many threads run, at most.
- Each `T` takes a byte at least: not an array of none, which C gives a
  byte and T none (S of docs/113-plain.md), so a buffer of them would have
  its elements a byte apart in no memory.
- It takes no refinement, of its index or of anything else, and gives
  back nothing.
- It has no type parameters, as the GPU calls it by its name, as it is.
- It has no effects, said or inferred: no `panic`, `alloc` or `unsafe`,
  and no `global`.
- Its name is its PTX's, one in its package, and neither `main` nor one
  that starts with `t_`, as the runtime's do.

```rust,error
#[kernel]
fn gather(i: usize, o: &mut f32, a: &[f32]) with {} {
    *o = a[i]; // error: can't prove `i < self.len()` for argument `i` of `index`
}
```

The index is a `usize` of which nothing is known, as an `extern fn`'s
arguments are: the kernel checks what it needs. Nothing proves `i` is
less than `a.len()`, so `gather` reads `a[i]` only `if i < a.len()`.

What a kernel means is a loop: a launch of `n` threads does what

```text
for i in 0..n { k(i, &mut o[i], &x[i], b, v) }
```

does on the CPU, with `n` cut to the length of the shortest buffer it's
given an element of, in any order of the indices, or all at once.

## The GPU's code

A program gets its package's kernels from `core::gpu::ptx() -> Ptx`, and
a library's from a call in the library: each package's kernels are a PTX
module of their own, whose names are their own. A `Ptx` has their PTX,
`text()`, and what each takes, `params(name)`: for each parameter after
its index, a `Param`, `Write(n)` for an `&mut T`, `Read(n)` for an `&T`,
`All(n)` for an `&[T]` and `Value(n)` for a `T`, where a `T` takes `n`
bytes. Only `ptx()` makes one, so what it says is the compiler's. `t
build`, and `t main.t`, compile it into the program, and only if it's
called. The interpreter can't make it, and stops at the call.

PTX is made from the C the C backend writes for the CPU (decision D1),
compiled by clang for NVIDIA's GPUs, its NVPTX target, which needs no CUDA
toolkit:

1. The kernels are monomorphised as a program of their own, of which they
   are the entries.
2. The C backend writes it as it does any program, for a platform of the
   GPU's (`DEVICE`): nothing to write to, no heap, and a halt that's
   `__builtin_trap()`, which only a check of what the checker proved, in
   a debug build, could reach.
3. Each kernel gets an entry, named as the kernel:
   `__attribute__((nvptx_kernel))`, taking each buffer as T's slice, its
   address and length, 16 bytes. Thread `i` (`ctaid.x * ntid.x + tid.x`)
   returns if it's past any buffer it takes an element of, and otherwise
   calls the kernel with element `i` of each.
4. clang compiles it to PTX, for `sm_52` and later:
   `--target=nvptx64-nvidia-cuda -O3 -ffp-contract=off -fno-math-errno
   -ffreestanding -S`.

`cuda` launches it: `Buffer::write()` and `read()` pass a buffer as a
kernel of T's takes it, and `Function::run(n, args)` runs `n` threads, in
blocks of 256. `write()` borrows the buffer mutably, so a launch can't
also pass it to be read. A launch refuses an argument that isn't what
`params` says: anything but a `Buffer`'s `write()` for an `&mut T`, or
its `read()` for an `&T` or `&[T]`, of `T`s of the size it says, and a
value of another size, or a buffer, for a `T`:

```text
let fake = [address, 4u64];                        // as a buffer is passed
smash.run(4, &[Arg::of(&fake), Arg::of(&mark), Arg::of(&v)])  // Err(Arguments)
```

## Why it's sound

> Each thread writes only its own elements, and reads only what no thread
> writes; so the threads' calls commute, and running them all at once
> does what the loop does. Each float operation rounds as on the CPU. And
> a launch gives a kernel only the GPU's buffers, as the compiler says it
> takes them, so it touches no other memory, the host's included.

- **K1 (each its own).** A kernel's effects are none, so in particular
  not `global` and not `unsafe`: it touches only what its arguments reach
  (docs/07-effects.md), which are its index, its values, its own element
  of each buffer it takes one of, and the whole buffers it takes as
  `&[T]`. The launch gives thread `i` element `i` of each, so two
  threads' `&mut T`s are distinct places, and an `&[T]` is never one
  written: an `&mut [T]`, which every thread would write, is refused, and
  a launch's buffers to write are borrowed mutably (`write()`), so none
  is also one to read. Calls that write disjoint places and read none of
  them commute, so the GPU's threads, in any order or at once, leave
  what `for i in 0..n` leaves.
- **K2 (what the launch passes proves nothing of the values).** A launch
  passes bytes, values of the host's and buffers' addresses and lengths.
  So a kernel's parameters are `Plain` types, every pattern of whose bytes
  is a value (P1 of docs/113-plain.md), with no refinement, its index too,
  as an export's are (docs/112-ffi.md): the kernel checks what it needs,
  as `product` checks its indices are in its buffers. And each `T` takes a
  byte at least, so its size is C's (S), and the elements the entry gives
  are where the buffer's are.
- **K3 (no effects).** The GPU has nothing for any: no heap to `alloc`
  from, no stream to write a panic to, and a thread can't stop the others.
  No `global`, as a static is the program's, in the host's memory. No
  `unsafe`, whose obligations the launch, which isn't T, can't keep.
- **K4 (the same floats).** The C backend writes each float operation as
  an operation of its own on C's `float` or `double`, `mul_add` as
  `__builtin_fma`, and clang compiles each, with `-ffp-contract=off`, to
  PTX's operation that rounds to nearest, `.rn`: `add.rn`, `sub.rn`,
  `mul.rn`, `div.rn`, `sqrt.rn` and, for `mul_add` alone, `fma.rn`. None
  is `.approx`, none `.ftz`, which flushes subnormals to zero, and no
  `fma` is made of a product and a sum. That's IEEE 754's rounding of
  each, the CPU's: so a kernel gives the CPU's bits, but for a NaN's,
  which T doesn't say (F7 of docs/101-floats.md), and which the GPU makes
  its own canonical NaN.
- **K5 (names).** Each kernel is a PTX entry named as it is, which `cuda`
  finds by that name: one in its package's module, and none the
  runtime's.
- **K6 (what a launch passes).** A GPU reaches the host's memory where
  the driver lets it: NVIDIA's does on Linux, with HMM, as on the RTX 5070
  these were tested on, and machines whose CPU and GPU share page tables
  do, with ATS. So an address a kernel's given could be any of the
  program's, and the argument above holds only if each buffer's address
  and length are a buffer's of the GPU's, of the kernel's element type.
  `ptx()` says, with the PTX, what each parameter is and how big its `T`
  is, from the kernel's signature, and only it makes a `Ptx`. `cuda`
  passes a buffer parameter only an argument a `Buffer<T>` made, of its
  own address and length, of a `T` that size, and a value parameter only
  a value. So each thread touches only elements of the GPU's buffers it's
  given, and what the GPU writes reaches the program only through
  `copy_to`, into `Plain` values (step 113): never a broken value of T's.
  A kernel of PTX written by hand has no such word on what it takes, and
  its code can write anywhere: loading one is `unsafe`
  (`Module::load_ptx`).

## Testing it

The rules are in `tests/t`: `kernel.t` runs kernels of every kind of
parameter on the CPU, `kernel_unused.t` has one the program never calls,
an `err_kernel_*` breaks each rule, and `err_soundness_kernel_static.t`
reaches a static through a closure and a call. Each rule's check was taken
out, one at a time, and a test failed each time. `tests/gpu` holds
programs that print their PTX, which `tests/extern.rs` checks on Linux,
whose clang has the NVPTX target: each module has the entries its program
says, and every float operation that rounds is `.rn`; `unfused.t`, a
product added to something, has no `fma`, and has one when clang may
contract. A library's kernels are in a module of their own, and a kernel
that reaches `core::gpu::ptx` is refused.

t-libs' `cuda/tests/lib.t` runs kernels of T's on the RTX 5070: a vector
added; the matrix product above, `matrix::mul`'s bits at five shapes; and
eight math functions of 4096 numbers of every magnitude from 2^-32 to
2^32, of either sign, `f32` and `f64`, whose bits are the same kernel's
run on the CPU. With `-ffp-contract=fast` in place of `off`, the product
and the math fail. And it refuses what isn't what a kernel takes: an
address and a length of the program's where it takes a buffer, a buffer of
`f32`s where it writes `u64`s, one to read where it writes, a buffer for a
value and a value for an element; `tests/gpu/kernels.t` prints what
`params` says of each kernel, which `tests/extern.rs` checks.

## Decisions

- **D1 (owner's): PTX from the C backend's C, through clang's NVPTX
  target,** rather than PTX written by T, a second backend, or CUDA C
  through NVRTC, which needs the CUDA toolkit this machine doesn't have.
  Each float operation of the C is one of T's, and clang keeps it so.
- **D2 (owner's): an element per thread.** A kernel's `&mut T` is its
  thread's own element, which makes threads' writes disjoint by their
  types alone, with nothing to prove, rather than a whole buffer and a
  refinement that ties each write's index to the thread's.
- **D3 (owner's): `core::gpu::ptx()`, the calling package's kernels,**
  their names unique in the package, rather than a file `t build` writes
  beside the program.
- **D4 (Claude's): typed launches later.** A kernel takes no refinement,
  as an export doesn't. A launch that proves a kernel's refinements, and
  is typed by its signature, so a wrong argument doesn't compile, is for
  when something needs one. That a launch needed no more than sizes
  checked was wrong: see D6.
- **D5 (Claude's): blocks of 256 threads** in `cuda`'s `run`, a 1-D grid,
  as every kernel here is.
- **D6 (owner's, retrospective 24): what each parameter is, with the
  PTX,** checked by the launch when it runs, and PTX written by hand
  `unsafe` to load, rather than every launch `unsafe` until a typed one.
  Retrospective 24 found that a GPU reaches the host's memory (K6), and
  wrote a refined value of the program's from safe code: a kernel given
  an address and a length of its own choosing, 16 bytes as a buffer is.

## Deliberately missing (coming later)

| Missing | Why it's missing |
|---|---|
| A launch that's typed by the kernel: refinements proved where it's launched, a wrong argument refused when it's checked, not when it runs | a kernel's signature as a type `cuda` can be generic in |
| Shared memory, barriers and atomics, for a sum of a buffer, or a tiled product | each a design of its own: a barrier every thread of a block reaches, a block's memory |
| 2-D and 3-D grids | an index of two or three `usize`s |
| A kernel generic in its element type | a PTX entry for each type it's launched at |
| Tensor cores, bf16 and fp16 | NVIDIA doesn't fully say how they round: only through an operation that promises a bound |
| Calling C, or another kernel, from a kernel | `unsafe`, and nothing needs it |

## Exercises

1. Why must a kernel take an `&mut T`? Say what `n` would be for one that
   doesn't, and what it would do.
2. Allow `&mut [T]`, and write the kernel whose result on the GPU isn't
   the loop's.
3. Write a sum of a buffer as a kernel. What does the rule that each
   thread writes only its own element stop, and what would a sum need?
4. Build a kernel's PTX with `-ffp-contract=fast` and find an input on
   which `a * b + c` gives other bits than on the CPU.
5. What would a launch have to prove for a kernel to take `i: { i: usize
   | i < a.len() }`?
6. Let `cuda`'s `launch` check only how big each argument is, as it did,
   and write the safe program that, on a GPU with HMM, changes a value of
   the host's whose refinement the checker relies on. Which argument does
   K6 refuse?

## Reading

- NVIDIA, *PTX ISA*: the rounding modifiers (`.rn`), `.ftz`, and
  `.approx`; *CUDA C++ Programming Guide*, on floating point and
  `-fmad`.
- N. Whitehead and A. Fit-Florea, *Precision & Performance: Floating
  Point and IEEE 754 Compliance for NVIDIA GPUs* (NVIDIA, 2011).
- LLVM, *User Guide for NVPTX Back-end*.
- G. E. Blelloch, *Programming Parallel Algorithms* (CACM 39(3), 1996):
  a map over indices, and why its calls commute.
- T. Henriksen et al., *Futhark: Purely Functional GPU-Programming with
  Nested Parallelism and In-Place Array Updates* (PLDI 2017).
