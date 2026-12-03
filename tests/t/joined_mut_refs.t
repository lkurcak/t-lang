// A reference an `if` picks, written through: where branches meet, what's
// declared behind it is what's declared behind each branch's, not what was
// there then, which a write changes (retrospective 23). Each was refused,
// "can't prove what's declared (one of the values the call has of its
// type)", where a branch's reference was to a value at no place: a field
// of a list's element, a box's value.
use alloc::boxed::Box;
use alloc::list::List;

#[derive(Copy, Discard)]
struct Pair { key: u8, right: u8 }

fn pick(first: &mut u8, s: &mut [Pair], c: bool) with {} {
    if s.len() == 0 {
        return;
    }
    let r = if c { first } else { &mut s[0].right };
    *r = 7;
}

fn either(s: &mut List<Pair>, c: bool) -> &mut u8 with panic {
    if s.len() < 2 {
        panic("short");
    }
    if c { &mut s[0].key } else { &mut s[1].right }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut first = 0u8;
    let mut l: List<Pair> = List::new();
    l.push(Pair { key: 1, right: 2 });
    l.push(Pair { key: 3, right: 4 });
    pick(&mut first, l.as_mut_slice(), false);
    *either(&mut l, true) = 8;
    *either(&mut l, false) = 9;
    // What was lent may have changed length.
    if l.len() < 2 {
        return Ok(());
    }
    out.line(&f"{first} {l[0].right}")?; // expect: 0 7
    out.line(&f"{l[0].key} {l[1].right}")?; // expect: 8 9
    let mut b = if os.args.len() == 0 { Box::new(1u8) } else { Box::new(2u8) };
    *b = 5;
    let r = &mut *b;
    *r += 1;
    out.line(&*b)?; // expect: 6
    let o = if os.args.len() == 0 { Some(&mut l[1].key) } else { None };
    if let Some(k) = o {
        *k = 0;
    }
    out.line(&l[1].key)?; // expect: 0
    Ok(())
}
