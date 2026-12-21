#!/usr/bin/env python3
"""Builds T's site, lkurcak.github.io/t-lang: the README, the language
reference and the design notes, as an mdBook (`site/book.toml`).

    python3 scripts/site.py

It needs `mdbook` on `PATH` (or `$MDBOOK`), the version `pages.yml` pins. The
pages are copied to `target/site/src` as they sit in the repo (`README.md`,
`docs/*.md`), with a `SUMMARY.md` that lists the design notes in the order of
their steps, so a new note is on the site with no line added for it. A link
to a file of the repo that isn't a page, `../core/lib.t`, goes to it on
GitHub. The site is written to `target/site/book`, whose `index.html` a
browser opens as it is.

It fails on a link to a file that isn't there, or to a heading that isn't
there as mdBook names it, which GitHub may have named otherwise: it says
which, so a broken link doesn't reach the site.
"""

import html
import os
import posixpath
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "https://github.com/lkurcak/t-lang"
OUT = ROOT / "target" / "site"

# A link's target in Markdown, `[text](target)`, and a fenced block's fence.
LINK = re.compile(r"\]\(([^()\s]+)\)")
FENCE = re.compile(r"^\s*```")
SCHEME = re.compile(r"^[a-z][a-z0-9+.-]*:", re.I)


def step(name):
    """Sorts `docs/06c.1-opaque-types.md` after `06c-..` and before `06d-..`,
    and `100-..` after `96-..`."""
    number = name.split("-", 1)[0]
    digits = re.match(r"\d*", number).group()
    return (int(digits) if digits else 1 << 30, number[len(digits) :], name)


def title(path):
    for line in (ROOT / path).read_text().splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    sys.exit(f"{path}: no `# ` title on its first heading")


def pages():
    docs = sorted((p.name for p in (ROOT / "docs").glob("*.md")), key=step)
    notes = [f"docs/{n}" for n in docs if n[0].isdigit()]
    other = [f"docs/{n}" for n in docs if not n[0].isdigit() and n != "reference.md"]
    return notes, other


def summary(notes, other):
    def entry(path):
        # A title's brackets would end the link early.
        text = title(path).replace("[", r"\[").replace("]", r"\]")
        return f"- [{text}]({path})"

    lines = ["# Summary", "", "[Introduction](README.md)", ""]
    lines += [entry("docs/reference.md"), "", "# Design notes", ""]
    lines += [entry(p) for p in notes]
    lines += ["", "# How `t` works", ""]
    lines += [entry(p) for p in other]
    return "\n".join(lines) + "\n"


def rewrite(path, text, staged, errors):
    """`text`, the page at `path`, with each link to a file of the repo that
    isn't a page pointed at GitHub, and each line of T a `#` starts doubled,
    as mdBook hides those lines of a `rust` block and shows `##` as `#`."""
    out = []
    fence = None
    for number, line in enumerate(text.splitlines(keepends=True), 1):
        if FENCE.match(line):
            info = line.strip()[3:]
            fence = None if fence is not None else info.split(",")[0].strip()
            out.append(line)
            continue
        if fence is not None:
            if fence == "rust" and re.match(r"\s*#(?![\[!])", line):
                line = line.replace("#", "##", 1)
            out.append(line)
            continue
        # Only what's outside `code` is Markdown.
        def point(m):
            return "](" + target(path, number, m.group(1), staged, errors) + ")"

        parts = line.split("`")
        for i in range(0, len(parts), 2):
            parts[i] = LINK.sub(point, parts[i])
        out.append("`".join(parts))
    return "".join(out)


def target(path, number, link, staged, errors):
    if SCHEME.match(link) or link.startswith("#"):
        return link
    file, _, anchor = link.partition("#")
    resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), file))
    if resolved in staged:
        return link
    if resolved.startswith("..") or not (ROOT / resolved).exists():
        errors.append(f"{path}:{number}: links to {link}, which isn't there")
        return link
    kind = "tree" if (ROOT / resolved).is_dir() else "blob"
    return f"{REPO}/{kind}/main/{resolved}" + (f"#{anchor}" if anchor else "")


def stage():
    notes, other = pages()
    staged = ["README.md", "docs/reference.md", *notes, *other]
    if (OUT / "src").exists():
        shutil.rmtree(OUT / "src")
    errors = []
    for path in staged:
        dest = OUT / "src" / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(rewrite(path, (ROOT / path).read_text(), set(staged), errors))
    (OUT / "src" / "SUMMARY.md").write_text(summary(notes, other))
    shutil.copy(ROOT / "site" / "book.toml", OUT / "book.toml")
    return staged, errors


def anchors(staged):
    """Each link between pages whose heading isn't in the page it names, as
    mdBook built them: mdBook names a heading's anchor as GitHub does, mostly."""
    book = OUT / "book"
    ids = {}

    def page_ids(page):
        if page not in ids:
            text = (book / page).read_text()
            ids[page] = set(re.findall(r'\bid="([^"]+)"', text))
        return ids[page]

    errors = []
    for path in staged:
        page = path[: -len(".md")] + ".html"
        text = (book / page).read_text()
        main = text[text.find("<main>") : text.find("</main>")]
        for href in re.findall(r'href="([^"]+)"', main):
            href = html.unescape(href)
            if SCHEME.match(href) or "#" not in href:
                continue
            file, _, anchor = href.partition("#")
            linked = page
            if file:
                linked = posixpath.normpath(posixpath.join(posixpath.dirname(page), file))
            if not (book / linked).exists():
                errors.append(f"{path}: links to {href}, which isn't on the site")
            elif anchor not in page_ids(linked):
                errors.append(f"{path}: links to {href}, a heading {linked} doesn't have")
    return errors


def main():
    if sys.argv[1:]:
        sys.exit(__doc__)
    staged, errors = stage()
    subprocess.run([os.environ.get("MDBOOK", "mdbook"), "build", str(OUT)], check=True)
    errors += anchors(staged)
    if errors:
        sys.exit("\n".join(errors))
    print(f"{OUT / 'book' / 'index.html'}: {len(staged)} pages")


if __name__ == "__main__":
    main()
