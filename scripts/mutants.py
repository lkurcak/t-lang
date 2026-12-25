#!/usr/bin/env python3
"""Mutants of the programs in `tests/t` and `examples`, for a retrospective.

    scripts/mutants.py BEFORE AFTER [--same] [--jobs N] [--each N] [--seed S] [--out DIR]
                       [--only WORD...]

BEFORE is a `t` from before the steps looked at, a release's, and AFTER is
this checkout's (`target/quick/t`). Each mutant, a program of one file with
a line or three changed (a line gone or twice, a `&` for a `&mut`, a name for
one nearby, a number, an operator, a type, a `with`, a call with a `by`), is
checked by both. Kept, each with what was said of it, under DIR (`mutants`,
here):

- `crash_before`, `crash_after`: the checker stopped on a mistake of its own,
  a panic or a stack that ran out, where it should have said an error.
- `timeout_before`, `timeout_after`: it took more than 30 seconds.
- `unsound`: AFTER took it, and its interpreter then stopped it as a program
  the checker was wrong about ("type soundness violated").
- `taken`: BEFORE refused it and AFTER takes it. Each is a program a step
  made checkable, or a hole it opened: read them.
- `refused`: BEFORE took it and AFTER refuses it.
- `differs`, with `--same`, for steps that should change no answer: any
  difference in what the two say.

`scripts/shrink.py` makes one of them small. With `--only`, the mutants are
of the programs whose names have one of the words, the steps' own: of all
3,000 or so, few mutants reach what a step added.

Retrospective 27's 29,005 found two mistakes older than its steps this way,
neither by a probe written for them: `t check` running out of stack on a
closure that gives a `&mut` of no place, and a nested function's bounds read
as those of the function around it, since 0.8.0.
"""
import argparse
import glob
import hashlib
import os
import random
import re
import subprocess
import tempfile
import time
from multiprocessing import Pool

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KEYWORDS = set(
    """fn let mut if else for in while loop match return break continue struct enum impl trait
with ensures invariant ends by law effect where use mod pub export const static true false self Self as type
unsafe move ref dyn sealed old panic alloc global derive measure""".split()
)
TYPES = ["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize"]
OPS = [
    ("+", "-"), ("-", "+"), ("<=", "<"), ("<", "<="), (">=", ">"), (">", ">="), ("==", "!="),
    ("!=", "=="), ("+= 1", "+= 2"), ("-= 1", "-= 2"), ("+ 1", "+ 2"), ("&&", "||"), ("||", "&&"),
    ("*", "+"),
]  # fmt: skip


def idents(line):
    found = re.finditer(r"\b[a-z_][a-z0-9_]*\b", line)
    return [m for m in found if m.group() not in KEYWORDS and m.group() not in TYPES]


def code(line):
    return not line.lstrip().startswith("//")


def mutate(lines, rng):
    """`lines` with one change, or `None` if the change picked has nowhere to go."""
    lines = list(lines)
    n = len(lines)
    if n < 3:
        return None
    k = rng.randrange(17)
    i = rng.randrange(n)

    def pick(pred):
        found = [j for j, line in enumerate(lines) if pred(line)]
        return rng.choice(found) if found else None

    def indent(j):
        return re.match(r"\s*", lines[j]).group()

    if k == 0:
        del lines[i]
    elif k == 1:
        lines.insert(i, lines[i])
    elif k == 2 and i + 1 < n:
        lines[i], lines[i + 1] = lines[i + 1], lines[i]
    elif k == 3:
        j = pick(lambda l: "&mut " in l)
        if j is None:
            return None
        lines[j] = lines[j].replace("&mut ", "&", 1)
    elif k == 4:
        j = pick(lambda l: re.search(r"&(?!mut|&)", l) is not None and "//" not in l)
        if j is None:
            return None
        m = rng.choice(list(re.finditer(r"&(?!mut|&)", lines[j])))
        lines[j] = lines[j][: m.start()] + "&mut " + lines[j][m.end() :]
    elif k == 5:
        j = pick(lambda l: "let mut " in l)
        if j is None:
            return None
        lines[j] = lines[j].replace("let mut ", "let ", 1)
    elif k == 6:
        # A name for another from nearby.
        j = pick(lambda l: idents(l) and code(l))
        if j is None:
            return None
        near = [m.group() for l in lines[max(0, j - 6) : j + 6] for m in idents(l)]
        m = rng.choice(idents(lines[j]))
        w = rng.choice(near)
        if w == m.group():
            return None
        lines[j] = lines[j][: m.start()] + w + lines[j][m.end() :]
    elif k == 7:
        j = pick(lambda l: re.search(r"\b\d+\b", l) is not None and code(l))
        if j is None:
            return None
        m = rng.choice(list(re.finditer(r"\b\d+\b", lines[j])))
        v = int(m.group())
        w = rng.choice([v + 1, max(v - 1, 0), 0, 1, 2, 255, 256, v * 2, 65535])
        lines[j] = lines[j][: m.start()] + str(w) + lines[j][m.end() :]
    elif k == 8:
        a, b = rng.choice(OPS)
        j = pick(lambda l: a in l and code(l))
        if j is None:
            return None
        at = rng.choice([m.start() for m in re.finditer(re.escape(a), lines[j])])
        lines[j] = lines[j][:at] + b + lines[j][at + len(a) :]
    elif k == 9:
        # A move, a borrow or a write of something the line names.
        j = pick(lambda l: l.rstrip().endswith(";") and idents(l))
        if j is None:
            return None
        w = rng.choice(idents(lines[j])).group()
        new = rng.choice(
            ["let _m = %s;", "let _m = &%s;", "let _m = &mut %s;", "%s = %s;", "%s += 1;", "%s -= 1;"]
        )
        lines.insert(j + rng.randrange(2), indent(j) + new % ((w,) * new.count("%s")))
    elif k == 10:
        j = pick(lambda l: l.rstrip().endswith(";") or l.rstrip().endswith("{"))
        if j is None:
            return None
        lines.insert(j + 1, indent(j) + rng.choice(["continue;", "break;", "return;"]))
    elif k == 11:
        a, b = rng.choice(TYPES), rng.choice(TYPES)
        j = pick(lambda l: re.search(r"\b%s\b" % a, l) is not None)
        if j is None or a == b:
            return None
        lines[j] = re.sub(r"\b%s\b" % a, b, lines[j], count=1)
    elif k == 12:
        # A line from elsewhere, here.
        lines.insert(i, lines[rng.randrange(n)])
    elif k == 13:
        j = pick(lambda l: ".iter()" in l or " in " in l)
        if j is None:
            return None
        line = lines[j]
        if ".iter()" in line:
            other = rng.choice([".iter().rev()", ".iter().enumerate()", ".iter().skip(1)", ""])
            lines[j] = line.replace(".iter()", other, 1)
        elif re.search(r"for (\w+) in ", line):
            lines[j] = line.replace(" in ", " in it: ", 1)
        else:
            return None
    elif k == 14:
        j = pick(lambda l: "with {}" in l or "with panic" in l)
        if j is None:
            return None
        line = lines[j]
        if "with panic" in line:
            lines[j] = line.replace("with panic", "with {}", 1)
        else:
            lines[j] = line.replace("with {}", "", 1)
    elif k == 15:
        # A call made only for what it proves, or made after all; or a
        # function that says it ends, as one called so has to.
        j = pick(lambda l: re.match(r"\s+(by )?[a-z][\w.:]*\(.*\);|.*with \{\} \{", l) is not None)
        if j is None:
            return None
        line = lines[j]
        if "with {} {" in line:
            lines[j] = line.replace("with {} {", "with {} ends {", 1)
        elif line.lstrip().startswith("by "):
            lines[j] = line.replace("by ", "", 1)
        else:
            lines[j] = indent(j) + "by " + line.lstrip()
    else:
        j = pick(lambda l: re.search(r"\b(\w+) \+= 1;", l) is not None)
        if j is None:
            return None
        v = re.search(r"\b(\w+) \+= 1;", lines[j]).group(1)
        new = rng.choice(["if %s > 3 { %s += 1; }", "%s = %s + 1;", "if %s > 0 { %s -= 1; }", "%s = 0;"])
        lines.insert(j + 1, indent(j) + new % ((v,) * new.count("%s")))
    return lines


def run(binary, args, path, timeout=30):
    try:
        p = subprocess.run(
            [binary] + args + [path], capture_output=True, timeout=timeout, cwd=os.path.dirname(path)
        )
        return p.returncode, (p.stdout + p.stderr).decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return None, "took more than %d seconds" % timeout


def crashed(result):
    """Did `t` stop on its own mistake? A thread's id is in what a panic says."""
    code, said = result
    return code not in (0, 1, None) or "thread '" in said or "internal error" in said


def without_threads(said):
    return re.sub(r"thread '[^']*' \(\d+\)", "thread", said)


def work(job):
    seed, files, each, before, after, same, out = job
    rng = random.Random(seed)
    counts = {}

    def keep(kind, name, text, notes):
        counts[kind] = counts.get(kind, 0) + 1
        d = os.path.join(out, kind)
        os.makedirs(d, exist_ok=True)
        stem = os.path.join(d, "%s_%s" % (name, hashlib.sha1(text.encode()).hexdigest()[:10]))
        with open(stem + ".t", "w") as f:
            f.write(text)
        with open(stem + ".txt", "w") as f:
            f.write(notes)

    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "m.t")
        for _ in range(each):
            src = rng.choice(files)
            with open(src) as f:
                lines = f.read().split("\n")
            mutant = lines
            for _ in range(rng.choice([1, 1, 1, 2, 2, 3])):
                mutant = mutate(mutant, rng) or mutant
            if mutant == lines:
                continue
            text = "\n".join(mutant)
            with open(path, "w") as f:
                f.write(text)
            name = os.path.basename(src)[:-2]
            counts["mutants"] = counts.get("mutants", 0) + 1
            b, a = run(before, ["check"], path), run(after, ["check"], path)
            both = "--- before: %s\n%s\n--- after: %s\n%s" % (b[0], b[1], a[0], a[1])
            for which, r in (("before", b), ("after", a)):
                if r[0] is None:
                    keep("timeout_" + which, name, text, both)
                elif crashed(r):
                    keep("crash_" + which, name, text, both)
            if None in (b[0], a[0]):
                continue
            if same and (b[0], without_threads(b[1])) != (a[0], without_threads(a[1])):
                keep("differs", name, text, both)
            if a[0] == 0:
                ran = run(after, ["run", "--interp"], path, timeout=20)
                notes = "%s\n--- run: %s\n%s" % (both, ran[0], ran[1])
                if "type soundness violated" in ran[1]:
                    keep("unsound", name, text, notes)
                elif b[0] == 1:
                    keep("taken", name, text, notes)
            elif b[0] == 0 and a[0] == 1:
                keep("refused", name, text, both)
    return counts


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("before")
    ap.add_argument("after")
    ap.add_argument("--same", action="store_true", help="keep every difference in what the two say")
    ap.add_argument("--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--each", type=int, default=1000, help="mutants a job")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--out", default="mutants")
    ap.add_argument("--only", nargs="+", help="only programs whose names have one of these words")
    args = ap.parse_args()
    files = sorted(glob.glob(ROOT + "/tests/t/*.t")) + sorted(glob.glob(ROOT + "/examples/*.t"))
    files = [f for f in files if os.path.getsize(f) < 20000]
    if args.only:
        files = [f for f in files if any(w in os.path.basename(f) for w in args.only)]
    before, after, out = (os.path.abspath(p) for p in (args.before, args.after, args.out))
    jobs = [(args.seed * 100003 + j, files, args.each, before, after, args.same, out) for j in range(args.jobs)]
    started = time.time()
    total = {}
    with Pool(args.jobs) as pool:
        for counts in pool.imap_unordered(work, jobs):
            for k, v in counts.items():
                total[k] = total.get(k, 0) + v
    print("%d programs, %d seconds: %s" % (len(files), time.time() - started, total))


if __name__ == "__main__":
    main()
