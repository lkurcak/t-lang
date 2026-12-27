#!/usr/bin/env python3
"""Each chain of `&`, `&mut` and `Box` up to three long, given in each place where a shorter one is
wanted, honest and lying: the lie writes to the variable, or through a `&mut` of the chain, before
what was got through it is read. All in one file, for `backlog/mutants-in-process/bulk.rs`.

    python3 backlog/coerced-lends/chains.py write PROGRAMS
    target/quick/examples/bulk PROGRAMS 40 > SAID
    python3 backlog/coerced-lends/chains.py read SAID

No lie may be `OK`, but those of a `&'static str`, which is copied out of what's lent; and none, nor
an honest one, may be `PANIC`.
"""
import collections
import itertools
import re
import sys

HEAD = """use alloc::boxed::Box;

#[derive(Discard)]
struct S { v: u8 }

#[derive(Discard)]
struct H<T> { h: T }

trait Get { type G; fn get(&self) -> Self::G; fn take(self) -> Self::G; }

impl<'b> Get for &'b S {
    type G = &'b S;
    fn get(&self) -> &'b S { *self }
    fn take(self) -> &'b S { self }
}

impl S { fn me(&self) -> &S { self } }

fn id<T>(x: T) -> T { x }
fn two<'a, 'b>(s: &'a &'b S) -> &'b S { *s }
fn one<'b>(s: &'b S) -> &'b S { s }
fn list<'a, 'b>(s: &'a [&'b S]) -> &'b S { match s.first() { Some(x) => *x, None => panic("") } }
fn pair<'a, 'b>(s: &'a (&'b S, u8)) -> &'b S { s.0 }
fn maybe<'a, 'b>(s: &'a Option<&'b S>) -> &'b S { match s { Some(x) => *x, None => panic("") } }
fn put<'a, 'b>(d: &'a mut &'b S, s: &'b S) { *d = s; }

"""
# What's borrowed: its type, two values, and what's read of it.
OF = {
    "u8": ("7u8", "9u8", "r"),
    "&'static str": ('"seven"', '"nine"', "r.len()"),
    "[u8; 3]": ("[7u8; 3]", "[9u8; 3]", "r.len()"),
    "S": ("S { v: 7 }", "S { v: 9 }", "r.v"),
}
WANTED = [["&"], ["&", "&"], ["&mut "], ["&mut ", "&"], ["&", "&", "&"]]
GIVEN = ["%s", "&%s", "&mut %s", "id(%s)", "{ %s }", "&id(%s)", "&{ %s }", "H { h: %s }.h"]
GIVEN += ["if yes { %s } else { %s }"]
# And of an `S` alone, more places than an argument's, a `let`'s and a field's.
PLACES = """@.get()|(&@).get()|@.take()|@.me()|list(&[@])|list([@].as_slice())|list(&[&*z, @])|pair(&(@, 1))
pair(&(&*@, 1))|maybe(&Some(@))|maybe(&Some(&*@))|two(if yes { &@ } else { &z })|two(&loop { break @; })
two(match yes { true => &@, false => &z })|one(if yes { @ } else { z })|(|| two(&@))()|(|| one(@))()
{ let q: &&S = &@; *q }|{ let q: &S = @; q }|{ let w: [&S; 1] = [@]; w[0] }|{ let w: (&S, u8) = (@, 1); w.0 }
{ let mut w: &S = z; put(&mut w, @); w }|{ let mut w: &S = z; w = @; w }|{ let w: &[&S] = &[@]; w[0] }
{ let &w: &&S = &@; w }|{ let (w, _): (&S, u8) = (@, 2); w }|two(&&*@)|two(&one(@))|two(id(&@))
two(&{ let t: &S = @; t })|loop { break one(@); }""".replace("\n", "|").split("|")


def programs():
    for (of, (first, second, read)), n in itertools.product(OF.items(), (1, 2, 3)):
        for chain in itertools.product(["&", "&mut ", "box"], repeat=n):
            if chain[0] == "box":
                continue
            lets = "    let mut a: %s = %s;\n    let yes = true;\n" % (of, first)
            last = "a"
            for k, c in enumerate(chain):
                lets += "    let mut p%d = %s;\n" % (k, "Box::new(%s)" % last if c == "box" else c + last)
                last = "p%d" % k
            unique = itertools.takewhile(lambda k: chain[k] != "&", range(n))
            lies = [None, "a"] + ["*" * (k + 1) + "p%d" % k for k in unique]
            gets = []
            for wanted in WANTED:
                inner = {"[u8; 3]": [of, "[u8]"], "&'static str": [of, "str"]}.get(of, [of])
                for to in inner:
                    names = ["'a", "'c"][: len(wanted) - 1] + ["'b"]
                    parts = ["&%s %s" % (l, "mut " * ("mut" in w)) for w, l in zip(wanted, names)]
                    result = parts[-1] + to
                    f = "fn th<%s>(s: %s%s) -> %s { %ss }\n\n" % (
                        ", ".join(names), "".join(parts), to, result, "*" * (len(wanted) - 1),
                    )  # fmt: skip
                    t = "".join(wanted) + to
                    for given in GIVEN:
                        e = given.replace("%s", last)
                        gets.append((f, "    let r = th(%s);\n" % e))
                        gets.append((f, "    let w: %s = %s;\n    let r = th(w);\n" % (t, e)))
                        gets.append((f, "    let h: H<%s> = H { h: %s };\n    let r = th(h.h);\n" % (t, e)))
            if of == "S":
                z = "    let one_more = S { v: 1 };\n    let z = &one_more;\n"
                for place in PLACES:
                    for e in ("%s", "*%s", "(&%s)", "(&mut %s)", "(&*%s)", "id(%s)"):
                        gets.append(("", z + "    let r = %s;\n" % place.replace("@", e % last)))
            for (f, get), lie in itertools.product(gets, lies):
                write = "    %s = %s;\n" % (lie, second) if lie else ""
                name = "// %s, %s\n" % ("a lie" if lie else "honest", of)
                main = "fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {\n"
                main += "    let mut out = os.stdout;\n" + lets + get + write + "    out.line(&%s)\n}\n" % read
                yield name + HEAD + f + main


if sys.argv[1] == "write":
    with open(sys.argv[2], "w") as out:
        out.write("\n\x01\n".join(programs()))
else:
    said = dict(re.findall(r"^(\d+) (\w+)", open(sys.argv[2]).read(), re.M))
    counts = collections.Counter()
    for i, p in enumerate(programs()):
        counts[p[3 : p.index("\n")], said.get(str(i), "refused")] += 1
    for (which, what), n in sorted(counts.items()):
        print("%6d %s: %s" % (n, which, what))
