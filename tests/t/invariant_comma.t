// Two invariants are `invariant a, b`, as they're `invariant a invariant
// b`, as `ensures` takes them (docs/137-t-grep-found.md).
use core::num::greatest;

fn count(s: &[u8]) -> usize with {} {
    let mut i: usize = 0;
    let mut n: usize = 0;
    while i < s.len() invariant i <= s.len(), n <= i {
        if s[i] == b'a' {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}

fn up(m: u8) -> u8 with {} {
    let mut i: u8 = 0;
    loop invariant i <= m, {
        if i == m {
            return i;
        }
        i = i + 1;
    }
}

fn counted<I: Iterator + Discard>(it: I, cap: usize) -> { n: usize | n <= cap }
with I::e
where
    I::Item: Discard,
{
    let mut n: usize = 0;
    for _x in jt: it
        invariant n <= cap, n + jt.most() <= greatest::<usize>() where I: BoundedIterator
    {
        if n < cap {
            n = n + 1;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count(b"banana"))?;            // expect: 3
    out.line(&up(4))?;                       // expect: 4
    out.line(&counted(b"abc".iter(), 2))?;   // expect: 2
    Ok(())
}
