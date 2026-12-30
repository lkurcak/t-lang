#!/usr/bin/env python3
"""Mutants of `tests/t` by tokens, where `scripts/mutants.py` changes lines: some tokens put in
parentheses, in a closure, in `Some(..)` or behind a `&`, a call's arguments taken away, a name or a
token for another, some tokens in place of others. All in one file, for `examples/bulk.rs`.

    python3 scripts/tokens.py OUT COUNT SEED
    cargo run --profile quick --example bulk -- OUT THREADS
"""
import glob
import os
import random
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOKEN = re.compile(
    r"//[^\n]*|\s+|b?\"(?:\\.|[^\"\\])*\"|b?'(?:\\.[^']*|[^'\\])'|'[a-z_]\w*|\d+\.\d+\w*|\w+|::|->|=>"
    r"|\.\.=|\.\.|==|!=|<=|>=|&&|\|\||[+\-*/%]=|.",
    re.S,
)
OPEN = {"(": ")", "[": "]", "{": "}"}
AROUND = [("(", ")")] * 4 + [("(", " | _)"), ("(_ | ", ")"), ("(", ",)"), ("[", "]"), ("{ ", " }")] + [
    ("&", ""), ("&mut ", ""), ("*", ""), ("!", ""), ("-", ""), ("|| ", ""), ("move || ", ""),
    ("(|| ", ")()"), ("|_x| ", ""), ("Some(", ")"), ("Box::new(", ")"),
]  # fmt: skip


def real(tokens):
    return [i for i, t in enumerate(tokens) if not t.isspace() and not t.startswith("//")]


def some(rng, tokens):
    """The first and last of a few tokens in a row whose brackets are all closed."""
    at = real(tokens)
    for _ in range(20):
        a = rng.randrange(len(at))
        b = min(len(at), a + rng.choice([1, 1, 2, 3, 4, 5, 7, 9]))
        depth, low = 0, 0
        for i in at[a:b]:
            depth += (tokens[i] in OPEN) - (tokens[i] in OPEN.values())
            low = min(low, depth)
        if depth == 0 and low == 0:
            return at[a], at[b - 1]
    return at[0], at[0]


def mutate(rng, tokens, others):
    tokens = list(tokens)
    kind, at = rng.random(), real(tokens)
    if kind < 0.45:
        (a, b), (before, after) = some(rng, tokens), rng.choice(AROUND)
        tokens[a] = before + tokens[a]
        tokens[b] += after
    elif kind < 0.6:
        # A call without its `(..)`.
        opened, calls = [], []
        for i, t in enumerate(tokens):
            if t in OPEN:
                opened.append(i)
            elif t in OPEN.values() and opened:
                o = opened.pop()
                if t == ")" and o and tokens[o - 1].isidentifier():
                    calls.append((o, i))
        if calls:
            a, b = rng.choice(calls)
            del tokens[a : b + 1]
    elif kind < 0.75:
        names = [i for i in at if tokens[i].isidentifier()]
        if names:
            tokens[rng.choice(names)] = tokens[rng.choice(names)]
    elif kind < 0.85:
        (a, b), (c, d) = some(rng, tokens), some(rng, tokens)
        tokens[a : b + 1] = tokens[c : d + 1]
    elif kind < 0.93:
        tokens[rng.choice(at)] = rng.choice(others)
    else:
        del tokens[rng.choice(at)]
    return TOKEN.findall("".join(tokens))


def main():
    out, count, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    files = sorted(glob.glob(ROOT + "/tests/t/*.t") + glob.glob(ROOT + "/examples/*.t"))
    texts = [(f, open(f).read()) for f in files if os.path.getsize(f) < 5000]
    parsed = [TOKEN.findall(text) for f, text in texts if "/err_" not in f]
    rng = random.Random(seed)
    programs = []
    for _ in range(count):
        tokens, other = rng.choice(parsed), rng.choice(parsed)
        for _ in range(rng.choice([1, 1, 1, 2])):
            tokens = mutate(rng, tokens, [other[i] for i in real(other)])
        programs.append("".join(tokens))
    with open(out, "w") as f:
        f.write("\n\x01\n".join(programs))


if __name__ == "__main__":
    main()
