#!/usr/bin/env python3
"""Float speed: each benchmark here in T, Rust and C, built, checked to give
the same answer, and timed (docs/105-float-speed.md).

    bench/float/run.py                 # every benchmark, every build
    bench/float/run.py nbody dot       # only these
    bench/float/run.py --runs 7        # best of 7 runs (default 5)
    bench/float/run.py --t PATH        # a `t` other than target/quick/t
    bench/float/run.py --builds "t,rust"   # only these builds

Each build is one way of compiling: `t` as `t build` does, a debug build
(clang if there's one, at `-O3`), and `t release`, as `t build --release`
does; `t gcc` and `t gcc release` the same with `CC=gcc`; Rust at `-C
opt-level=3`, as `cargo build --release` does; C with the flags `t build`
gives it, by clang and by gcc. None contracts `a * b + c` to one rounding
or reorders sums: Rust never does, and C is given `-ffp-contract=off`, as
`t build` gives it. So each answer must be the same, to the bit, and the
script stops if one isn't; but of the math functions of `f32`, which the C
library doesn't round correctly (glibc's `sinf` misses on 1.3% of the
inputs here), only builds of the same language must agree, and the row is
marked `*`.

Times are wall-clock seconds, the least of the runs, and the table gives
each beside Rust's.
"""

import argparse
import os
import pathlib
import platform
import shutil
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent

# Each benchmark: its file's name, then the runs to time, each a label
# and the program's arguments. A math function of `f32`'s run is
# compared only within each language (see above).
BENCHMARKS = [
    ("nbody", [("", ["20000000"])]),
    ("spectral", [("", ["4000"])]),
    ("mandelbrot", [("", ["4000"])]),
    ("dot", [("", ["4096", "200000"]), ("lanes", ["4096", "200000", "lanes"])]),
    # 800, not 768 or 1024: a row of those is a multiple of 2048 bytes, so a
    # column falls in a few of the cache's sets, and the naive multiply
    # measures the cache, not the code (docs/105-float-speed.md).
    ("matmul", [("naive", ["800"]), ("tiled", ["800", "tiled"])]),
    (
        "math",
        [
            (f, [f, "10000000"])
            for f in (
                "exp exp2 ln log2 sin cos tan atan pow tanh exp_m1 ln_1p sinh cosh asin acos"
                " atan2 asinh acosh atanh cbrt hypot sin_pi cos_pi expf lnf sinf cosf tanhf"
            ).split()
        ],
    ),
]

# The runs whose answers the C library's functions needn't give: those of
# `f32`'s math functions, and of `f64`'s `cbrt`, `sin_pi` and `cos_pi`, which
# glibc's miss on some of the inputs here.
WITHIN_LANGUAGE = {f"math {f}" for f in "expf lnf sinf cosf tanhf cbrt sin_pi cos_pi".split()}

# T's flags for the C compiler, as `cgen::compile` gives them.
T_CFLAGS = [
    "-std=c11",
    "-O3",
    "-ffp-contract=off",
    "-fno-math-errno",
    "-fstack-clash-protection",
]


def builds(t):
    """Each build: its name, the language, and how it compiles `src` to
    `out`."""

    def t_build(env, flags):
        def go(src, out):
            return [t, "build", *flags, "-o", out, src], env

        return go

    def rust(flags):
        def go(src, out):
            return ["rustc", "-C", "opt-level=3", *flags, "-o", out, src], {}

        return go

    def c(cc, flags):
        def go(src, out):
            return [cc, *flags, "-o", out, src, "-lm"], {}

        return go

    return [
        ("t", "t", t_build({}, [])),
        ("t release", "t", t_build({}, ["--release"])),
        ("t gcc", "t", t_build({"CC": "gcc"}, [])),
        ("t gcc release", "t", t_build({"CC": "gcc"}, ["--release"])),
        ("rust", "rs", rust([])),
        ("c clang", "c", c("clang", T_CFLAGS)),
        ("c gcc", "c", c("gcc", T_CFLAGS)),
    ]


def answer(text):
    """The numbers a run printed, as floats, so `1.5` and `1.5000000000000000`
    are the same answer."""
    return [float(w) for w in text.split()]


def best(exe, args, runs):
    """The least wall-clock time of `runs` runs of `exe` with `args`, and
    what the first printed."""
    out, least = None, float("inf")
    for _ in range(runs):
        start = time.perf_counter()
        p = subprocess.run([exe, *args], capture_output=True, text=True, check=True)
        least = min(least, time.perf_counter() - start)
        out = out if out is not None else p.stdout
    return least, out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("only", nargs="*", help="benchmarks to run (default: all)")
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--t", default=str(ROOT / "target" / "quick" / "t"))
    parser.add_argument("--builds", default="", help="comma-separated build names")
    a = parser.parse_args()

    chosen = [b for b in BENCHMARKS if not a.only or b[0] in a.only]
    wanted = [w for w in a.builds.split(",") if w]
    every = [b for b in builds(a.t) if not wanted or b[0] in wanted]
    names = [b[0] for b in every]

    print(f"# {platform.processor() or platform.machine()}, {cpu()}")
    print(f"# {version([a.t, '--version'])}; {version(['rustc', '--version'])};")
    print(f"# {version(['gcc', '--version'])}; {version(['clang', '--version'])}")
    print(f"# best of {a.runs} runs, seconds (and how many times Rust's)\n")
    width = max(len(n) for n in names) + 2
    print(f"{'':20}" + "".join(f"{n:>{width + 7}}" for n in names))

    with tempfile.TemporaryDirectory() as tmp:
        for bench, runs in chosen:
            exes = {}
            for name, lang, go in every:
                exe = os.path.join(tmp, f"{bench}-{name.replace(' ', '-')}")
                cmd, env = go(str(HERE / f"{bench}.{lang}"), exe)
                p = subprocess.run(cmd, capture_output=True, text=True, env={**os.environ, **env})
                if p.returncode != 0:
                    sys.exit(f"{bench} ({name}) didn't build:\n{p.stderr}")
                exes[name] = exe
            for label, args in runs:
                row = f"{bench} {label}".strip()
                times, answers = {}, {}
                for name in names:
                    times[name], out = best(exes[name], args, a.runs)
                    answers[name] = answer(out)
                langs = {name: lang for name, lang, _ in every}
                for name in names:
                    if row in WITHIN_LANGUAGE:
                        first = next(n for n in names if langs[n] == langs[name])
                    else:
                        first = names[0]
                    if answers[name] != answers[first]:
                        sys.exit(f"{row}: {name} says {answers[name]}, {first} {answers[first]}")
                if row in WITHIN_LANGUAGE:
                    row = row + " *"
                rust = times.get("rust")
                cells = []
                for name in names:
                    ratio = f"({times[name] / rust:.2f})" if rust else ""
                    cells.append(f"{times[name]:>{width}.3f} {ratio:>6}")
                print(f"{row:20}" + "".join(cells), flush=True)


def cpu():
    try:
        for line in open("/proc/cpuinfo"):
            if line.startswith("model name"):
                return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return platform.machine()


def version(cmd):
    if not shutil.which(cmd[0]) and not os.path.exists(cmd[0]):
        return f"no {cmd[0]}"
    p = subprocess.run(cmd, capture_output=True, text=True)
    return (p.stdout or p.stderr).splitlines()[0].strip()


if __name__ == "__main__":
    main()
