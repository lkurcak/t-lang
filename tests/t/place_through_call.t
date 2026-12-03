// A field of what a call gives a reference to is a place, `(*get(p)).x`,
// as a field of a variable that's a reference is: it can be assigned, and
// borrowed, and what's borrowed is the field itself, not a copy of it.
use alloc::boxed::Box;
use alloc::list::List;
use alloc::map::Map;
use alloc::string::String;

#[derive(Discard)]
struct Mod { name: String, doc: Option<String>, uses: u8 }

#[derive(Discard)]
struct Prog { mods: List<Mod>, count: u8 }

fn module<'a>(p: &'a mut Prog, i: usize) -> &'a mut Mod with panic { p.mods.get_mut(i).unwrap() }

fn first(p: &Prog) -> &Mod with panic { p.mods.get(0).unwrap() }

fn uses(p: &Prog, i: usize) -> u8 with panic { p.mods.get(i).unwrap().uses }

impl Prog {
    fn last(&mut self) -> &mut Mod with panic {
        let n = self.mods.len();
        module(self, n - 1)
    }
}

#[derive(Discard)]
struct Inner { x: u8 }

#[derive(Discard)]
struct Outer { inner: Inner, boxed: Box<Inner> }

fn outer(o: &mut Outer) -> &mut Outer { o }

fn boxed(o: &mut Outer) -> &mut Box<Inner> { &mut o.boxed }

fn set(x: &mut u8, v: u8) {
    *x = v;
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut p = Prog { mods: List::new(), count: 0 };
    p.mods.push(Mod { name: String::from("a"), doc: None, uses: 0 });
    p.mods.push(Mod { name: String::from("b"), doc: None, uses: 0 });

    // Assigned: the old value is dropped, the new one is the field's.
    module(&mut p, 0).doc = Some(String::from("first"));
    module(&mut p, 0).uses += 2;
    p.last().uses = 5;
    p.mods.get_mut(1).unwrap().uses *= 3;
    out.line(&f"{first(&p).doc:?} {uses(&p, 0)} {uses(&p, 1)}")?; // expect: Some("first") 2 15

    // Borrowed by a `let`: the field, so a write through it is the field's.
    let r = &mut module(&mut p, 1).uses;
    *r = 7;
    out.line(&uses(&p, 1))?; // expect: 7
    set(&mut p.last().uses, 8);
    out.line(&uses(&p, 1))?; // expect: 8

    // Borrowed shared, a field that isn't `Copy`: no copy, no move.
    let name = &first(&p).name;
    out.line(name)?; // expect: a

    // Through fields, and through a reference and a box.
    let mut o = Outer { inner: Inner { x: 1 }, boxed: Box::new(Inner { x: 2 }) };
    outer(&mut o).inner.x = 3;
    boxed(&mut o).x = 4;
    let b = &mut outer(&mut o).boxed.x;
    *b += 1;
    out.line(&f"{o.inner.x} {o.boxed.x}")?; // expect: 3 5

    // In a closure, which then borrows what the call is given.
    let mut bump = || module(&mut p, 0).uses += 1;
    bump();
    bump();
    out.line(&uses(&p, 0))?; // expect: 4

    // A map's value.
    let mut m: Map<u8, Inner> = Map::new();
    m.insert(1, Inner { x: 0 });
    m.get_mut(&1).unwrap().x = 9;
    out.line(&m.get(&1).unwrap().x)?; // expect: 9

    // The value first, then the place: `p.count` is read before `p` is lent.
    p.count = 4;
    module(&mut p, 0).uses = p.count;
    out.line(&uses(&p, 0))?; // expect: 4
    Ok(())
}
