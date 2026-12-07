#!/usr/bin/env python3
"""`t check` of every program in a directory, by two `t`s, timed.

    scripts/time_checks.py OLD NEW DIR [--jobs N] [--limit SECONDS]

Each program is checked by OLD and then NEW, on one of N threads, each
stopped at the limit (60 seconds). Prints how many took over 1, 5 and 30
seconds by each, the total, the slowest by NEW, each that NEW took over half
as long again as OLD to check, and each whose verdict differs: accepted,
refused (a type error) or stopped. For a retrospective's random probes,
refused ones too (CLAUDE.md, "Speed"); `scripts/loops.py` makes some.
"""
import argparse
import concurrent.futures
import glob
import os
import subprocess
import time


def check(t, path, limit):
    start = time.perf_counter()
    try:
        r = subprocess.run([t, "check", path], capture_output=True, text=True, timeout=limit)
    except subprocess.TimeoutExpired:
        return limit, "stopped"
    took = time.perf_counter() - start
    if r.returncode == 0:
        return took, "accepted"
    return took, "refused" if "type error" in r.stderr else "failed"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("old")
    ap.add_argument("new")
    ap.add_argument("dir")
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--limit", type=float, default=60)
    args = ap.parse_args()
    old, new = os.path.abspath(args.old), os.path.abspath(args.new)
    files = sorted(glob.glob(os.path.join(args.dir, "*.t")))

    def both(f):
        return f, check(old, f, args.limit), check(new, f, args.limit)

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        res = list(pool.map(both, files))
    for f, (_, vo), (_, vn) in res:
        if vo != vn:
            print(f"verdict: {f}: {vo}, then {vn}")
    print(f"{len(res)} programs")
    for over in (1, 5, 30):
        o = sum(r[1][0] > over for r in res)
        n = sum(r[2][0] > over for r in res)
        print(f"over {over} s: {o}, then {n}")
    print(f"in all: {sum(r[1][0] for r in res):.1f} s, then {sum(r[2][0] for r in res):.1f} s")
    for f, (to, vo), (tn, vn) in sorted(res, key=lambda r: -r[2][0])[:5]:
        print(f"slowest: {f}: {to:.2f} s {vo}, then {tn:.2f} s {vn}")
    for f, (to, _), (tn, _) in res:
        if tn > 1.5 * to and tn > 0.5:
            print(f"slower: {f}: {to:.2f} s, then {tn:.2f} s")


if __name__ == "__main__":
    main()
