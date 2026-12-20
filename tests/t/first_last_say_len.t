// `first`, `last` and `get` give a `Some` exactly where there's a value,
// so it says the length (docs/137-t-grep-found.md).
use alloc::list::List;

fn tail(s: &[u8]) -> u8 with {} {
    match s.last() {
        Some(_) => s[s.len() - 1],
        None => 0,
    }
}

fn head(l: &List<u8>) -> u8 with {} {
    if l.first().is_some() { l[0] } else { 0 }
}

fn at(a: &[u8; 4], s: &[u8], l: &List<u8>, i: usize) -> u32 with {} {
    if a.get(i).is_some() && s.get(i).is_some() && l.get(i).is_some() {
        a[i] as u32 + s[i] as u32 + l[i] as u32
    } else {
        0
    }
}

fn set(s: &mut [u8], i: usize) with {} {
    if s.get_mut(i).is_some() {
        s[i] = 9;
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&tail(b"ab/"))?; // expect: 47
    out.line(&tail(b""))?;    // expect: 0
    let mut l = List::new();
    out.line(&head(&l))?;     // expect: 0
    l.push(1u8);
    l.push(2u8);
    l.push(3u8);
    out.line(&head(&l))?;     // expect: 1
    out.line(&at(&[10, 20, 30, 40], b"abc", &l, 2))?; // expect: 132
    out.line(&at(&[10, 20, 30, 40], b"abc", &l, 3))?; // expect: 0
    let mut b = [1u8, 2];
    set(b.as_mut_slice(), 1);
    set(b.as_mut_slice(), 2);
    out.line(&b[1])?;         // expect: 9
    Ok(())
}
