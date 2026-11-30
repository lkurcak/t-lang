#!/usr/bin/env python3
"""Which branches of core's math functions the hardest inputs go through (retrospective 22).

    scripts/math/coverage.py [fn ...]      every `f64` function if none is named

Of each function, it runs core's C, built with gcc's `--coverage`, on CI's vectors
(tests/math/vectors.txt) and on random inputs drawn as the searches for the vectors
draw them, `$N` of each kind (10 million if not said): uniform bits, and each of the
function's ranges in vectors.c. Then it prints the lines of core/float/math.t and fix.t
that random inputs reach and at most two vectors do. The vectors are the hardest inputs,
those nearest halfway between two floats, so they're what shows a path that's a bit off:
a branch none of them goes through is checked by random inputs alone, which see an error
only if it's large. Each such branch wants a search of its own in vectors.c, as
`exp_m1`'s series did: before 0.115.1 it was 2^-68.9 off where it said 2^-76, and tested
with 2^-72, which no test saw. Left out are the arms that return a tier's decision, as
the hardest inputs go through each tier to the last, which decides them.

It also says how many answers differed from MPFR's, as check.sh does. Needs gcc, gcov,
MPFR and GMP; `$T` is the `t` to build with, target/release/t if not said.
"""

import gzip
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
T = os.environ.get("T", os.path.join(ROOT, "target/release/t"))
N = int(os.environ.get("N", "10000000"))
P = os.cpu_count() or 4
FILES = {"<core>/float/math.t": "core/float/math.t", "<core>/float/fix.t": "core/float/fix.t"}
BINARY = {"pow", "atan2", "hypot"}


def ranges():
    """Each function's search ranges in vectors.c, as check.c's arguments."""
    src = open(os.path.join(HERE, "vectors.c")).read()
    table = src[src.index("} RANGES[] = {"):src.index("enum { N_RANGES")]
    table = re.sub(r"/\*.*?\*/", "", table, flags=re.S)
    out = {}
    for name, body in re.findall(r'\{"(\w+)",([^{}]*)\}', table):
        parts = [p.strip() for p in body.split(",") if p.strip()]
        nums = [p for p in parts if not p.startswith(".")]
        named = dict(p[1:].split("=") for p in parts if p.startswith("."))
        named = {k.strip(): v.strip() for k, v in named.items()}
        f = [float.fromhex(v) if "0x" in v else float(v) for v in nums]
        if named.get("log"):
            at = named.get("at", "0")
            # Both sides of `at`, even of a search of one (`acosh`'s): the other's
            # inputs are out of the function's domain, and go nowhere.
            args = ["log", at, repr(f[0]), repr(f[1])]
        elif name in BINARY:
            args = ["range2"] + [repr(v) for v in f]
        else:
            args = ["range"] + [repr(v) for v in f]
        out.setdefault(name, []).append(args)
    return out


def build(tmp, fns):
    with open(os.path.join(tmp, "exports.t"), "w") as e:
        for f in fns:
            if f in BINARY:
                e.write(f"extern fn m_{f}_f64(x: f64, y: f64) -> f64 with {{}} {{ x.{f}(y) }}\n")
            else:
                e.write(f"extern fn m_{f}_f64(x: f64) -> f64 with {{}} {{ x.{f}() }}\n")
        e.write("fn main() {}\n")
    # `t build`'s C as gcc preprocesses it, which keeps its `#line`s.
    env = dict(os.environ, CC="gcc", T_LANG_CFLAGS="-O0 -c -Dmain=t_program_main -save-temps=obj")
    subprocess.run([T, "build", "-o", os.path.join(tmp, "exports.o"), "exports.t"], cwd=tmp, env=env, check=True)
    # A `#line` before every line of C, as `t build` writes one only where the T line
    # changes, and the C lines after it would count on from it; and the declarations at
    # a function's start, to no line of T.
    mark = re.compile(r'^# (\d+) "([^"]*)"')
    cur, out = None, []
    for line in open(os.path.join(tmp, "exports.i")):
        m = mark.match(line)
        if m:
            cur = m.groups()
            continue
        if re.match(r"^(static |extern )?[A-Za-z_].*\)\s*\{\s*$", line):
            cur = ("1", "<prologue>")
            out.append(line)
            continue
        if cur:
            out.append(f'# {cur[0]} "{cur[1]}"\n')
        out.append(line)
    open(os.path.join(tmp, "fixed.i"), "w").write("".join(out))
    cflags = ["-std=c11", "-O0", "--coverage", "-ffp-contract=off", "-fno-math-errno", "-pthread"]
    subprocess.run(["gcc", *cflags, "-c", "-o", "fixed.o", "fixed.i"], cwd=tmp, check=True)
    subprocess.run(["gcc", "-std=gnu11", "-O2", "-pthread", "-I", HERE, "-o", "check",
                    os.path.join(HERE, "check.c"), "fixed.o", "-lgcov", "-lmpfr", "-lgmp", "-lm"],
                   cwd=tmp, check=True)


def run(tmp, fn, into, args, stdin=None):
    """Runs check on `args`, its counts into directory `into`; how many answers were wrong."""
    os.makedirs(into, exist_ok=True)
    env = dict(os.environ, GCOV_PREFIX=into, GCOV_PREFIX_STRIP=str(tmp.count("/")), THREADS="1")
    cmd = [os.path.join(tmp, "check"), fn, "f64"]
    if stdin is not None:
        outs = [subprocess.run(cmd + args, env=env, input=stdin, capture_output=True, text=True).stdout]
    else:
        # P processes of one thread each, as gcov's counters aren't shared between
        # threads; each writes its counts as it ends, and gcov adds them up.
        ps = [subprocess.Popen(cmd + args + [str(N // P), str(1000 + k)], env=env,
                               stdout=subprocess.PIPE, text=True) for k in range(P)]
        outs = [p.communicate()[0] for p in ps]
    wrong = 0
    for o in outs:
        m = re.search(r"(\d+) wrong of", o)
        wrong += int(m.group(1)) if m else 1
        if "not" in o:
            sys.stdout.write("".join(l + "\n" for l in o.splitlines() if " not " in l))
    return wrong


def counts(tmp, d):
    shutil.copy(os.path.join(tmp, "fixed.gcno"), d)
    subprocess.run(["gcov", "-j", "-o", d, os.path.join(tmp, "fixed.o")], cwd=d, capture_output=True, check=True)
    out = {}
    for f in json.load(gzip.open(os.path.join(d, "fixed.gcov.json.gz")))["files"]:
        if f["file"] in FILES:
            for l in f["lines"]:
                k = (FILES[f["file"]], l["line_number"])
                out[k] = out.get(k, 0) + l["count"]
    return out


def main():
    rs = ranges()
    fns = sys.argv[1:] or list(rs)
    tmp = tempfile.mkdtemp(prefix="t-coverage-")
    try:
        build(tmp, fns)
        vec = {}
        for line in open(os.path.join(ROOT, "tests/math/vectors.txt")):
            w = line.split()
            if w[1] == "f64":
                vec.setdefault(w[0], []).append(" ".join(w[2:-1]))
        random, hard, wrong = {}, {}, 0
        for fn in fns:
            a, b = os.path.join(tmp, fn, "random"), os.path.join(tmp, fn, "vectors")
            wrong += run(tmp, fn, a, ["bits"])
            for args in rs.get(fn, []):
                wrong += run(tmp, fn, a, args)
            wrong += run(tmp, fn, b, ["list"], "\n".join(vec.get(fn, [])) + "\n")
            for into, d in ((random, a), (hard, b)):
                for k, c in counts(tmp, d).items():
                    if c:
                        into.setdefault(k, {})[fn] = c
            print(f"{fn}: done", file=sys.stderr)
        report(random, hard)
        print(f"{wrong} answers differed from MPFR's")
        return 1 if wrong else 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def report(random, hard):
    src = {f: open(os.path.join(ROOT, f)).read().split("\n") for f in FILES.values()}
    owner = {}
    for f, lines in src.items():
        cur = None
        for i, l in enumerate(lines, 1):
            m = re.match(r"\s*(?:export |pub )?fn (\w+)", l)
            if m:
                cur = m.group(1)
            owner[(f, i)] = cur
    last = None
    for k in sorted(random):
        f, n = k
        a = sum(random[k].values())
        b = sum(hard.get(k, {}).values())
        if a == 0:
            continue
        code = src[f][n - 1].strip() if n <= len(src[f]) else ""
        if a == 0 or b > 2 or not code or code.startswith("//") or re.fullmatch(r"[\}\)\];,]*", code):
            continue
        if re.match(r"(pub |export )?fn ", code) or re.search(r"Option::Some\(\w+\) =>", code):
            continue
        if (f, owner[k]) != last:
            print(f"{f} {owner[k]}")
            last = (f, owner[k])
        who = ",".join(sorted(random[k]))
        print(f"  {n:5}  random {a:<10} vectors {b:<2} {who[:24]:24} {code[:72]}")


if __name__ == "__main__":
    sys.exit(main())
