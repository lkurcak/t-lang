#!/usr/bin/env python3
"""Random functions of nested loops, for timing what the checker refuses too.

    scripts/loops.py OUT [N] [--seed S]

Writes N programs to OUT, each a function of one to three nested loops over
ranges, enumerated ranges and ranges by a step, each bounded by a parameter
or an outer loop's variable, adding sums of products of their variables to a
`u64`, some under an `if`. About half say `with {}`, which a sum that can
overflow makes `t check` refuse; the rest have their effects inferred, which
the same sum makes `panic`. Either way the proofs that fail are the slow ones:
0.136.1 took over a minute to check 47 of 300 programs much like these
(docs/61-proof-search.md, "What a lemma follows from"). Time them with
`scripts/time_checks.py`.
"""
import argparse
import os
import random


def program(rng):
    params = ["n", "m"]
    names = []
    lines = []
    indent = "    "
    for d in range(rng.choice([1, 2, 2, 3])):
        bound = rng.choice(params + [v for v in names if v.startswith("i")])
        lo = rng.choice(["0", "1"])
        kind = rng.choice(["range", "enumerate", "enumerate", "step"])
        v = f"i{d}"
        if kind == "range":
            lines.append(f"{indent}for {v} in {lo}..{bound} {{")
            names.append(v)
        elif kind == "enumerate":
            lines.append(f"{indent}for (q{d}, {v}) in ({lo}..{bound}).enumerate() {{")
            names += [v, f"q{d}"]
        else:
            step = rng.choice(["2", "3", "k"])
            lines.append(f"{indent}for {v} in ({lo}..{bound}).step_by({step}) {{")
            names.append(v)
        indent += "    "
    for _ in range(rng.choice([1, 1, 2])):
        terms = []
        for _ in range(rng.choice([1, 2, 3])):
            a = rng.choice(names + params)
            if rng.random() < 0.5:
                terms.append(f"{a} * {rng.choice(names + params)}")
            else:
                terms.append(a)
        sum_ = f"acc = acc + ({' + '.join(terms)}) as u64;"
        if rng.random() < 0.3:
            cond = f"{rng.choice(names)} < {rng.choice(params + names)}"
            lines.append(f"{indent}if {cond} {{ {sum_} }}")
        else:
            lines.append(f"{indent}{sum_}")
    while len(indent) > 4:
        indent = indent[:-4]
        lines.append(f"{indent}}}")
    effects = rng.choice(["", " with {}"])
    body = "\n".join(lines)
    return f"""fn f(n: usize, m: usize, k: {{ k: usize | k > 0 }}) -> u64{effects} {{
    let mut acc: u64 = 0;
{body}
    acc
}}

fn main() {{
    let _ = f(3, 4, 2);
}}
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out")
    ap.add_argument("n", nargs="?", type=int, default=300)
    ap.add_argument("--seed", type=int, default=28)
    args = ap.parse_args()
    rng = random.Random(args.seed)
    os.makedirs(args.out, exist_ok=True)
    for i in range(args.n):
        with open(os.path.join(args.out, f"p{i:03}.t"), "w") as f:
            f.write(program(rng))


if __name__ == "__main__":
    main()
