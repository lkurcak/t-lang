#!/usr/bin/env python3
"""Builds T's site, lkurcak.github.io/t-lang: the README, the book, the
language reference, the library and the design notes, as an mdBook
(`site/book.toml`).

    python3 scripts/site.py

It needs `mdbook` on `PATH` (or `$MDBOOK`), the version `pages.yml` pins, and
a `t` built from the checkout (`target/quick/t`, or `$T`). The pages are
copied to `target/site/src` as they sit in the repo (`README.md`, `book/*.md`,
`docs/*.md`), beside those that `t doc` writes of `core`, `alloc` and `std`
from their doc comments (`library/core/iter.md`), with a `SUMMARY.md` that
lists the book's chapters in the order of their files' names and the design
notes in the order of their steps, so a new one is on the site with no line
added for it. A link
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
# A design note, as the library's doc comments name one: `docs/59`, or its file.
NOTE = re.compile(r"\bdocs/(\d[\w.-]*\w)")


def step(name):
    """Sorts `docs/06c.1-opaque-types.md` after `06c-..` and before `06d-..`,
    and `100-..` after `96-..`."""
    number = name.split("-", 1)[0]
    digits = re.match(r"\d*", number).group()
    return (int(digits) if digits else 1 << 30, number[len(digits) :], name)


def title(path):
    root = OUT / "src" if path.startswith("library/") else ROOT
    for line in (root / path).read_text().splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    sys.exit(f"{path}: no `# ` title on its first heading")


def pages():
    """The book's pages, its preface, chapters and appendices in the order
    of their names: not `NEXT.md`, the notes for its next edition, or any
    other in capitals. Then the design notes, and the other pages of `docs`."""
    book = sorted(p.name for p in (ROOT / "book").glob("*.md"))
    book = [f"book/{n}" for n in book if not n[0].isupper()]
    docs = sorted((p.name for p in (ROOT / "docs").glob("*.md")), key=step)
    notes = [f"docs/{n}" for n in docs if n[0].isdigit()]
    other = [f"docs/{n}" for n in docs if not n[0].isdigit() and n != "reference.md"]
    return book, notes, other


def library():
    """The library's pages, which `t doc` writes to `target/site/src`: a
    library's own, then its modules'."""
    t = os.environ.get("T", str(ROOT / "target" / "quick" / "t"))
    src = OUT / "src"
    doc = [t, "doc", "--out", str(src / "library"), "--source", f"{REPO}/blob/main"]
    subprocess.run(doc, check=True)
    of = lambda name: [f"library/{name}.md"] + sorted(
        p.relative_to(src).as_posix() for p in (src / "library" / name).rglob("*.md")
    )
    return [page for name in ["core", "alloc", "std"] for page in of(name)]


def named_notes(path, text, errors):
    """`text`, a part of a library's page that isn't code, with each design
    note it names a link to it."""

    def point(m):
        number = m.group(1).removesuffix(".md")
        notes = [n.name for n in (ROOT / "docs").glob("*.md")]
        found = [n for n in notes if n == f"{number}.md" or n.split("-", 1)[0] == number]
        if len(found) != 1:
            errors.append(f"{path}: {m.group()}: no such design note")
            return m.group()
        return f"[{m.group()}]({'../' * path.count('/')}docs/{found[0]})"

    return NOTE.sub(point, text)


def summary(book, library, notes, other):
    def entry(path):
        # A title's brackets would end the link early.
        text = title(path).replace("[", r"\[").replace("]", r"\]")
        indent = "  " * (path.count("/") - 1) if path.startswith("library/") else ""
        return f"{indent}- [{text}]({path})"

    lines = ["# Summary", "", "[Introduction](README.md)", ""]
    lines += ["# The book", ""]
    lines += [entry(p) for p in book]
    lines += ["", "# The language", ""]
    lines += [entry("docs/reference.md"), "", "# The library", ""]
    lines += [entry(p) for p in library]
    lines += ["", "# Design notes", ""]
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
            # What the book's blocks say after their language is for the
            # tests (`tests/docs.rs`): which file a listing is, and that a
            # session has the chapter's files as they end. The file's name
            # is for the reader too, who types it in: it goes above.
            if path.startswith("book/") and fence is not None:
                indent = line[: len(line) - len(line.lstrip())]
                for said in info.split(",")[1:]:
                    if said.startswith("file="):
                        out.append(f"{indent}<small>`{said[5:]}`</small>\n\n")
                line = line.replace(info, fence)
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
            if path.startswith("library/"):
                parts[i] = named_notes(path, parts[i], errors)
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
    book, notes, other = pages()
    if (OUT / "src").exists():
        shutil.rmtree(OUT / "src")
    api = library()
    staged = ["README.md", *book, "docs/reference.md", *api, *notes, *other]
    errors = []
    for path in staged:
        dest = OUT / "src" / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        text = (dest if path in api else ROOT / path).read_text()
        dest.write_text(rewrite(path, text, set(staged), errors))
    (OUT / "src" / "SUMMARY.md").write_text(summary(book, api, notes, other))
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
