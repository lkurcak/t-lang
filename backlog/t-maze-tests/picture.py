"""Plays t-maze on a pseudo-terminal and reads the picture: each frame's
colors, turned back into the characters the same maze has as text, so what
the game shows is checked against what `maze W H SEED > file` writes.

    python3 -I picture.py path/to/maze [agent]
"""

import fcntl
import os
import pty
import re
import select
import struct
import subprocess
import sys
import termios
import time

EXE = sys.argv[1]
# The colors of `draw.t`'s `colour`, as its `text` writes each.
CHARS = {250: "#", 236: " ", 94: "~", 24: ".", 61: ":", 51: "+", 220: "o", 172: "O", 46: "@", 196: "E"}
WAYS = {"k": (0, -1), "j": (0, 1), "h": (-1, 0), "l": (1, 0)}
ARROWS = {"k": "\x1b[A", "j": "\x1b[B", "l": "\x1b[C", "h": "\x1b[D"}


def check(what, ok):
    if not ok:
        sys.exit("FAIL: " + what)


def frame(raw):
    """A frame's picture, a string a line, and the lines under it."""
    picture, under = [], []
    for line in raw.split("\n"):
        color, cells, text = None, "", ""
        for code, char in re.findall("\x1b\\[([0-9;?]*[A-Za-z])|([^\r])", line):
            if code.startswith("48;5;"):
                color = int(code[5:-1])
            elif code == "0m":
                color = None
            elif char and color is not None:
                cells += CHARS[color]
            elif char:
                text += char
        check("a line's color ends with it", color is None)
        check("a line is all picture or all text", not (cells and text.strip()))
        if cells:
            picture.append(cells[::2])
        else:
            under.append(text)
    return picture, under


def play(args, keys, rows, cols):
    """The frames of a game on a terminal `cols` by `rows`: `keys` are strings
    to type, seconds to wait, or, after a `?`, text to wait for. The last key
    must stop the game."""
    pid, fd = pty.fork()
    if pid == 0:
        time.sleep(0.1)
        os.execv(EXE, [EXE, *args])
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    out = b""

    def read(quiet, most, until=None):
        nonlocal out
        end = time.time() + most
        while time.time() < end and not (until and until in out):
            if not select.select([fd], [], [], quiet)[0]:
                if until:
                    continue
                return True
            try:
                out += os.read(fd, 1 << 16)
            except OSError:
                return False
        return True

    read(0.3, 5)
    for k in keys:
        if isinstance(k, (int, float)):
            read(k, k)
        elif k.startswith("?"):
            read(0.1, 300, k[1:].encode())
        else:
            os.write(fd, k.encode())
            read(0.1, 0.15 if k in "bda" else 5)
    going = read(5, 3)
    if going:
        os.kill(pid, 9)
    os.waitpid(pid, 0)
    check(f"it stops at the last of {keys}", not going)
    text = out.decode().split("\x1b[?1049l")[0]
    # Clearing the screen goes to the top left too, and draws nothing.
    return [f for f in map(frame, text.split("\x1b[H")[1:]) if f[0]]


def as_text(w, h, seed):
    """The two pictures the maze has as text: the fewest steps, the quickest."""
    lines = subprocess.run([EXE, w, h, seed], capture_output=True, text=True).stdout.split("\n")
    high = 2 * int(h) + 1
    return lines[1 : 1 + high], lines[2 + high : 2 + 2 * high]


def bare(picture, you=(0, 0)):
    """A picture with no way on it, and you on square `you`."""
    rows = [list(r.translate(str.maketrans("oO.:+@", " ~ ~  "))) for r in picture]
    rows[2 * you[1] + 1][2 * you[0] + 1] = "@"
    return ["".join(r) for r in rows]


def walk(picture, keys):
    """Where `keys` take you from the start, in how many steps, how long."""
    x, y, steps, took = 0, 0, 0, 0
    for k in keys:
        dx, dy = WAYS[k]
        if picture[2 * y + 1 + dy][2 * x + 1 + dx] != "#":
            x, y, steps = x + dx, y + dy, steps + 1
            took += 4 if picture[2 * y + 1][2 * x + 1] in "~O" else 1
    return (x, y), steps, took


def along(picture):
    """The keys that follow the way drawn on `picture` from the start."""
    at, last, keys = (0, 0), None, ""
    while picture[2 * at[1] + 1][2 * at[0] + 1] != "E":
        for k, (dx, dy) in WAYS.items():
            if (dx, dy) != last and picture[2 * at[1] + 1 + dy][2 * at[0] + 1 + dx] in "oO":
                at, last, keys = (at[0] + dx, at[1] + dy), (-dx, -dy), keys + k
                break
        else:
            sys.exit("FAIL: the way drawn as text stops")
    return keys


def game():
    fewest, quickest = as_text("20", "8", "5")
    big = dict(rows=30, cols=100)
    # The maze is the text's, and each search ends as its way is drawn there.
    shown = play(["20", "8", "5"], ["b", 2.5, "d", 2.5, "l", "n", "q"], **big)
    check("the first frame is the maze", shown[0][0] == bare(fewest))
    ways = [p for p, u in shown if "From here" in u[0]]
    check("b draws the fewest steps", ways[0] == fewest)
    check("d draws the quickest way", ways[1] == quickest)
    for name in ["the fewest steps", "the quickest way"]:
        spread = ["".join(p) for p, u in shown if u[0].startswith(f"Searching for {name}")]
        lit = [sum(p.count(c) for c in ".:+") for p in spread]
        check(f"{name}: the search spreads", lit == sorted(lit) and lit[0] < lit[-1] / 4)
        check(f"{name}: its edge is shown", any("+" in p for p in spread))
    check("a step takes the way away", shown[-2][0] == bare(fewest, walk(fewest, "l")[0]))
    check("n is another maze", bare(shown[-1][0]) != bare(fewest))
    # Each key walks its way, as does each arrow, and walls stop you.
    for keys in ["ljhklkhj", "ljjhjlkkh"]:
        for typed in [list(keys), [ARROWS[k] for k in keys]]:
            shown = play(["20", "8", "5"], [*typed, "q"], **big)
            for i in range(len(keys) + 1):
                at, steps, took = walk(fewest, keys[:i])
                check(f"{keys[:i]!r} takes you to {at}", shown[i][0] == bare(fewest, at))
                check(f"{keys[:i]!r} is counted", shown[i][1][0] == f"Steps {steps}, time {took}.")
    # Out by the way with the fewest steps, which isn't the quickest.
    shown = play(["20", "8", "5"], [along(fewest), "q"], **big)
    last, under = shown[-1]
    check("it says what the quickest way takes", "The quickest way takes 61, in 34 steps." in under[0])
    # The way as text, but you're at its end and not at its start.
    drawn = [r.replace("@", "o").replace("E", "@") for r in quickest]
    check("and draws it", last == drawn)
    # `q` stops it in a search too.
    play(["20", "8", "5"], ["b", 0.2, "q"], **big)
    # With no size, the maze is as big as fits.
    for rows, cols in [(24, 80), (31, 91), (40, 120)]:
        p, under = play([], ["q"], rows, cols)[0]
        wide, high = 2 * len(p[0]), len(p) + len(under)
        fills = cols - 4 < wide <= cols and rows - 2 < high <= rows
        check(f"it fills {cols} by {rows}: {wide} by {high}", fills)


def agent():
    fewest, _ = as_text("20", "8", "5")
    keys = along(fewest)[:12]
    you, _, _ = walk(fewest, keys)
    shown = play(["20", "8", "5"], [keys, "a", "?back to your walk", "x", "a", 0.3, "q"], 30, 100)
    seen = [(p, u[0]) for p, u in shown]
    learned = [i for i, (_, u) in enumerate(seen) if "is learning" in u]
    done = next(i for i, (_, u) in enumerate(seen) if "The agent got out" in u)
    check("it learns once", max(learned) < done)
    at = [you]
    for p, u in seen[:done]:
        if "The agent walks" in u:
            at += [(r.index("@") // 2, y // 2) for y, r in enumerate(p) if "@" in r]
    steps = int(re.search(r"in (\d+) step", seen[done][1])[1])
    # A walk of 150 steps or more shows several a frame; this one is shorter.
    check(f"each of its {steps} steps is a frame", len(at) - 1 == steps < 150)
    far = [abs(a - c) + abs(b - d) for (a, b), (c, d) in zip(at, at[1:])]
    check("each goes to the next square", set(far) == {1})
    check("its trail is lit", "." in "".join(seen[done][0]))


agent() if sys.argv[2:] == ["agent"] else game()
print("picture ok")
