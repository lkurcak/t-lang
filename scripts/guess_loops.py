#!/usr/bin/env python3
"""Random loops whose guesses fall a walk at a time, for timing and probing them.

    scripts/guess_loops.py OUT [N] [--seed S]

Writes N programs to OUT, each a function of loops one to four deep (`for`
over a range, an enumerated range, a stride or a slice, and `while` with a
counter), changing one to three values: a count (`if v < 200 { v = v + 1; }`),
one that goes up by what another has left or doubles, one counted down, a sum
of a loop's variable, an index. Past the loops each is used where its way
matters, `v - 10`, `100 / x` or `a[k - 1]`, so a proof wants the guesses of
docs/123-counts-inferred.md and docs/130-one-way.md, and many take several
walks with them, as a guess at an outer loop falls only once an inner one
has. About two in three say `with {}`; a function whose proofs fail is
refused, and the rest have their effects inferred.

Retrospective 30 found with 1,500 of them (seed 30) what `scripts/loops.py`'s
didn't: 37 with a proof that a walk doesn't try, as it failed in the walk
before, that would succeed (lemma O3 of docs/130-one-way.md). Time them with
`scripts/time_checks.py`, and run what's accepted under `t run --interp`,
which checks each guess kept at its loop's head.
"""
import argparse
import os
import random

START = {"count": "10", "up": "1", "double": "1", "down": "n", "sum": "0", "index": "0"}


def program(rng):
    lines = []
    ind = "    "
    params = ["n: usize", "m: usize", "a: &[u8]"]
    if rng.random() < 0.3:
        # A product among the facts: its lemmas take part in every proof
        # that reaches `n`.
        params.append("_c: { c: &[u64] | c.len() == n * n }")
    effects = rng.choice([" with {}", " with {}", ""])
    lines.append(f"fn f0({', '.join(params)}) -> u64{effects} {{")
    values = []
    for j in range(rng.randint(1, 3)):
        kind = rng.choice(["count", "count", "up", "double", "down", "sum", "index"])
        ty = "usize" if kind in ("down", "index") else "u64"
        lines.append(f"{ind}let mut v{j}: {ty} = {START[kind]};")
        values.append((f"v{j}", kind))
    loop_vars = []
    depth = rng.choice([1, 2, 2, 3, 3, 4])
    for d in range(depth):
        bound = rng.choice(["n", "m"] + [v for v in loop_vars if v.startswith("i")])
        kind = rng.choice(["range", "range", "enum", "step", "slice", "while"])
        pad = ind * (d + 1)
        var = f"i{d}"
        if kind == "range":
            lines.append(f"{pad}for {var} in 0..{bound} {{")
            loop_vars.append(var)
        elif kind == "enum":
            lines.append(f"{pad}for ({var}, _e{d}) in (0..{bound}).enumerate() {{")
            loop_vars.append(var)
        elif kind == "step":
            lines.append(f"{pad}for {var} in (0..{bound}).step_by({rng.choice([2, 4, 64])}) {{")
            loop_vars.append(var)
        elif kind == "slice":
            lines.append(f"{pad}for _x{d} in a {{")
        else:
            lines.append(f"{pad}let mut w{d}: usize = 0;")
            lines.append(f"{pad}while w{d} < {bound} {{")
            loop_vars.append(f"w{d}")
        if rng.random() < 0.6 or d == depth - 1:
            body = ind * (d + 2)
            for name, kind in rng.sample(values, rng.randint(1, len(values))):
                if kind == "count":
                    lines.append(f"{body}if {name} < 200 {{ {name} = {name} + 1; }}")
                elif kind == "up":
                    other = rng.choice([v for v, k in values if k == "count"] or ["5"])
                    if other == "5":
                        lines.append(f"{body}if {name} < 1000 {{ {name} = {name} + 1; }}")
                    else:
                        lines.append(
                            f"{body}if {name} < 1000 && {other} <= 5 "
                            f"{{ {name} = {name} + (5 - {other}); }}"
                        )
                elif kind == "double":
                    lines.append(f"{body}if {name} < 1000 {{ {name} = {name} * 2; }}")
                elif kind == "down":
                    lines.append(f"{body}if {name} > 0 {{ {name} = {name} - 1; }}")
                elif kind == "sum":
                    var = rng.choice(loop_vars) if loop_vars else "1"
                    lines.append(f"{body}{name} = {name} + ({var} as u64) * 2;")
                else:
                    lines.append(f"{body}if {name} < a.len() {{ {name} = {name} + 1; }}")
        if rng.random() < 0.3 and loop_vars and loop_vars[-1].startswith("i"):
            lines.append(f"{ind * (d + 2)}let _t{d} = {loop_vars[-1]} + 64;")
    for d in reversed(range(depth)):
        pad = ind * (d + 1)
        if any(l.startswith(f"{pad}while w{d}") for l in lines):
            lines.append(f"{pad}{ind}w{d} = w{d} + 1;")
        lines.append(f"{pad}}}")
    uses = {
        "count": "({v} - 10)",
        "up": "(100 / {v})",
        "double": "(100 / {v})",
        "down": "(n - {v}) as u64",
        "sum": "{v}",
        "index": "(if {v} > 0 {{ a[{v} - 1] as u64 }} else {{ 0 }})",
    }
    lines.append(ind + " + ".join(uses[kind].format(v=name) for name, kind in values))
    lines.append("}")
    call = "f0(0, 2, &b, &[])" if "_c:" in lines[0] else "f0(3, 2, &b)"
    return "\n".join(lines) + f"""

fn main(os: std::Os) -> Result<(), std::io::Error> {{
    let mut out = os.stdout;
    let b: [u8; 5] = [1, 2, 3, 4, 5];
    out.line(&{call})?;
    Ok(())
}}
"""


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("out")
    ap.add_argument("n", nargs="?", type=int, default=1500)
    ap.add_argument("--seed", type=int, default=30)
    args = ap.parse_args()
    rng = random.Random(args.seed)
    os.makedirs(args.out, exist_ok=True)
    for i in range(args.n):
        with open(os.path.join(args.out, f"p{i:04}.t"), "w") as f:
            f.write(program(rng))


if __name__ == "__main__":
    main()
