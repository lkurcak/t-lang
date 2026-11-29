#!/usr/bin/env python3
"""Float speed: each benchmark here in T, Rust and C, built, checked to give
the same answer, and timed (docs/105-float-speed.md).

    bench/float/run.py                 # every benchmark, every build
    bench/float/run.py nbody dot       # only these
    bench/float/run.py --runs 7        # best of 7 runs (default 5)
    bench/float/run.py --t PATH        # a `t` other than target/release/t
    bench/float/run.py --builds "t,rust"   # only these builds

Each build is one way of compiling: `t` as `t build` does, a debug build
(clang if there's one, at `-O3`), and `t release`, as `t build --release`
does; `t gcc` and `t gcc release` the same with `CC=gcc`; Rust at `-C
opt-level=3`, as `cargo build --release` does; C with the flags `t build`
gives it, by clang and by gcc. None contracts `a * b + c` to one rounding
or reorders sums: Rust never does, and C is given `-ffp-contract=off`, as
`t build` gives it. So each answer must be the same, to the bit, and the
script stops if one isn't.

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
# and the program's arguments.
BENCHMARKS = [
    ("nbody", [("", ["20000000"])]),
    ("spectral", [("", ["4000"])]),
    ("mandelbrot", [("", ["4000"])]),
    ("dot", [("", ["4096", "200000"])]),
    # 800, not 768 or 1024: a row of those is a multiple of 2048 bytes, so a
    # column falls in a few of the cache's sets, and the naive multiply
    # measures the cache, not the code (docs/105-float-speed.md).
    ("matmul", [("naive", ["800"]), ("tiled", ["800", "tiled"])]),
    (
        "math",
        [
            ("exp", ["exp", "10000000"]),
            ("ln", ["ln", "10000000"]),
            ("sin", ["sin", "10000000"]),
            ("tanh", ["tanh", "10000000"]),
        ],
    ),
]

# T's flags for the C compiler, as `cgen::compile` gives them.
T_CFLAGS = ["-std=c11", "-O3", "-ffp-contract=off", "-fno-math-errno"]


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
    parser.add_argument("--t", default=str(ROOT / "target" / "release" / "t"))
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
                first = names[0]
                for name in names:
                    if answers[name] != answers[first]:
                        sys.exit(f"{row}: {name} says {answers[name]}, {first} {answers[first]}")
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
