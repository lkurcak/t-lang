#!/usr/bin/env python3
"""Shrinks a program of one file while `t` still says of it what it said.

    scripts/shrink.py T IN OUT [TEXT] [--check]

Takes out a line, or a block with its head and `}`, or only its head and `}`,
for as long as `T run --interp` of what's left still says TEXT ("type
soundness violated", unless it's given), of a program `T check` takes. With
`--check`, as long as `T check` itself says TEXT, for a checker that stops on
its own mistake or says an error it shouldn't. Writes what's left to OUT, and
prints it. For what `scripts/mutants.py` keeps.
"""
import argparse
import os
import subprocess


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("t")
    ap.add_argument("src")
    ap.add_argument("out")
    ap.add_argument("text", nargs="?", default="type soundness violated")
    ap.add_argument("--check", action="store_true", help="what `t check` says, not a run")
    args = ap.parse_args()
    t = os.path.abspath(args.t)
    trial = args.out + ".trial.t"

    def said(what):
        try:
            p = subprocess.run([t] + what + [trial], capture_output=True, timeout=60)
        except subprocess.TimeoutExpired:
            return None, ""
        return p.returncode, (p.stdout + p.stderr).decode("utf-8", "replace")

    def still(lines):
        with open(trial, "w") as f:
            f.write("\n".join(lines) + "\n")
        code, text = said(["check"])
        if args.check:
            return args.text in text
        return code == 0 and args.text in said(["run", "--interp"])[1]

    def block_end(lines, i):
        depth = 0
        for j in range(i, len(lines)):
            depth += lines[j].count("{") - lines[j].count("}")
            if depth <= 0:
                return j
        return None

    with open(args.src) as f:
        lines = f.read().rstrip("\n").split("\n")
    if not still(lines):
        raise SystemExit("it doesn't say %r to begin with" % args.text)
    changed = True
    while changed:
        changed = False
        i = 0
        while i < len(lines):
            smaller = []
            if lines[i].rstrip().endswith("{"):
                end = block_end(lines, i)
                if end is not None and end > i:
                    smaller.append(lines[:i] + lines[end + 1 :])
                    smaller.append(lines[:i] + lines[i + 1 : end] + lines[end + 1 :])
            smaller.append(lines[:i] + lines[i + 1 :])
            for s in smaller:
                if still(s):
                    lines, changed = s, True
                    break
            else:
                i += 1
    with open(args.out, "w") as f:
        f.write("\n".join(lines) + "\n")
    os.remove(trial)
    print("\n".join(lines))


if __name__ == "__main__":
    main()
