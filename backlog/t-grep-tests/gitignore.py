"""Makes random trees with random `.gitignore`s, and compares the files that
tgrep searches in each with those git doesn't ignore.

    python3 -I gitignore.py TGREP [SEED] [TREES]
"""

import os
import random
import subprocess
import sys
import tempfile

NAMES = ["a", "b", "ab", "a.o", "b.o", "foo", "foo.txt", "x y", "a]", "!a", "#a", "a-b", "build",
         "A", "a*", "a ", "b\\c"]
PARTS = ["a", "b", "*", "?", "**", "/", "**/", "/**", "[ab]", "[!a]", "[^b]", "[a-c]", "[]a]",
         "[!]a]", ".o", "foo", "build", "\\*", "\\!", " ", "\\ ", "-", "*.o", "foo.txt", "[", "]",
         "[a", "\\", "A", "[\\]a]", "[a\\-c]", "#"]


def tree(d, depth):
    os.makedirs(d, exist_ok=True)
    for name in random.sample(NAMES, random.randint(2, 6)):
        path = os.path.join(d, name)
        if depth > 0 and random.random() < 0.45:
            tree(path, depth - 1)
        else:
            with open(path, "w") as f:
                f.write("hit\n")


def rule():
    if random.random() < 0.4:
        return random.choice(["", "!"]) + random.choice(NAMES[:9])
    r = "".join(random.choice(PARTS) for _ in range(random.randint(1, 4)))
    r = random.choice(["", "", "", "!"]) + random.choice(["", "", "", "", "/"]) + r
    # git reads `***/` as `**/`, and neither tgrep nor ripgrep does.
    return rule() if "***" in r else r + random.choice(["", "", "", "", "/"])


def rules_of(root):
    """A `.gitignore` for a directory of the tree at `root`, and one for a directory above it,
    if there is one, which half the time says the opposite of a rule of the first."""
    deep = random.choice([d for d, _, _ in os.walk(root)])
    rules = {deep: [rule() for _ in range(random.randint(1, 2))]}
    if deep != root:
        r = rules[deep][0]
        against = r[1:] if r.startswith("!") else "!" + r
        above = random.choice([root, os.path.dirname(deep)])
        rules[above] = [random.choice([against, rule()]) for _ in range(random.randint(1, 2))]
    return rules


def main():
    tgrep = os.path.abspath(sys.argv[1])
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    trees = int(sys.argv[3]) if len(sys.argv) > 3 else 200
    random.seed(seed)
    differ = 0
    with tempfile.TemporaryDirectory() as tmp:
        # No `.gitignore` of the user's.
        env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=tmp, GIT_CONFIG_NOSYSTEM="1")
        for i in range(trees):
            root = os.path.join(tmp, str(i))
            tree(root, 3)
            rules = rules_of(root)
            for d, lines in rules.items():
                with open(os.path.join(d, ".gitignore"), "w") as f:
                    f.write("\n".join(lines) + "\n")
            subprocess.run(["git", "init", "-q", root], env=env, check=True)
            git = subprocess.run(["git", "ls-files", "-o", "-z", "--exclude-standard"], cwd=root,
                                 env=env, stdout=subprocess.PIPE, check=True).stdout
            want = {p for p in git.decode().split("\0") if p and not p.endswith(".gitignore")}
            out = subprocess.run([tgrep, "-l", "hit"], cwd=root, stdout=subprocess.PIPE).stdout
            got = {p for p in out.decode().split("\n") if p}
            if got != want:
                differ += 1
                said = {os.path.relpath(d, root): lines for d, lines in rules.items()}
                print(f"tree {i}: {said}\n  tgrep alone: {sorted(got - want)[:3]}"
                      f"\n  git alone: {sorted(want - got)[:3]}")
    print(f"seed {seed}: {trees} trees, {differ} differ")
    sys.exit(1 if differ else 0)


main()
