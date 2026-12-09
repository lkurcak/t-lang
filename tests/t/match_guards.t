// Guards on `match` arms (docs/129-guards.md): an arm runs only where its
// guard holds too, and where it doesn't, the arms after are tried.
use alloc::list::List;
use alloc::string::String;

#[derive(Discard)]
enum Button { Append(String), Clear, Digit(u8) }

// t-aoc26's fifth day: a guard that reads another variable.
fn press(b: Button, value: u64) -> u64 {
    match b {
        Button::Append(digits) if value == 0 => digits.len() as u64,
        Button::Append(digits) if digits.len() > 3 => 1000,
        Button::Append(_) => value * 10,
        Button::Clear => 0,
        Button::Digit(d) if d < 10 => value * 10 + d as u64,
        Button::Digit(_) => value,
    }
}

fn note(log: &mut u32, k: u32, b: bool) -> bool {
    *log = *log * 10 + k;
    b
}

// Guards run in order, each only where its pattern matched, and once.
fn order(o: Option<u8>, log: &mut u32) -> u8 {
    match o {
        None if note(log, 1, true) => 1,
        Some(x) if note(log, 2, x > 5) => 2,
        Some(x) if note(log, 3, x > 2) => 3,
        Some(_) => 4,
        None => 5,
    }
}

fn mk(n: u8) -> Option<u8> {
    if n > 2 { Some(n) } else { None }
}

fn name(x: u8) -> Option<String> {
    if x > 1 { Some(String::from("abcdef")) } else { None }
}

// A chain: what a `let` binds is there after it, and in the arm. What it
// binds by reference, into its own value, lasts the arm.
fn chain(o: Option<u8>) -> u8 {
    match o {
        Some(x) if let Some(y) = &mk(x) && *y > 3 => *y + x,
        Some(x) if let Some(x) = mk(x) => x * 10,
        Some(x) => x,
        None => 0,
    }
}

// A string a guard's `let` takes is dropped where a condition after it
// doesn't hold.
fn dropped(o: Option<u8>) -> usize {
    match o {
        Some(x) if let Some(s) = name(x) && s.len() > 10 => s.len(),
        Some(x) if let Some(s) = name(x) && s.len() > 3 => s.len() + 1,
        _ => 0,
    }
}

// What the arm does to what it matched, once the guard has held.
fn countdown(mut o: Option<u8>) -> u8 {
    let mut n = 0u8;
    loop {
        match o {
            Some(x) if x > 0 => {
                o = Some(x - 1);
                n = n + 1;
            },
            _ => break,
        }
    }
    n
}

// Alternatives binding the same variable at different places.
fn either(t: (u8, u8)) -> u8 {
    match t {
        (x, 0) | (0, x) if x > 5 => x,
        (x, y) => x + y,
    }
}

// A guard with a `match` with guards in it, and a closure.
fn nested(o: Option<u8>, p: Option<u8>) -> u8 {
    match o {
        Some(x) if match p {
            Some(y) if y > x => true,
            _ => false,
        } => 1,
        Some(x) if (|| x > 5)() => 2,
        Some(_) => 3,
        None => 4,
    }
}

// What a `&mut` binds is read in the guard and changed in the arm.
fn through(o: &mut Option<u8>) {
    match o {
        Some(x) if *x > 3 => *x = 0,
        Some(x) => *x = *x + 1,
        None => {},
    }
}

// Leaving from a guard.
fn leaves(o: Option<u8>) -> Option<u8> {
    match o {
        Some(x) if mk(x)? > 3 => Some(1),
        Some(_) => Some(2),
        None => None,
    }
}

// A list read in place, through a reference.
fn first(o: &Option<List<u8>>) -> u8 {
    match o {
        Some(l) if let Some(f) = l.get(0) && *f > 1 => *f,
        Some(_) => 1,
        None => 0,
    }
}

struct Fd { n: u8 }

fn close(fd: Fd) -> u8 {
    let Fd { n } = fd;
    n
}

// A linear value read in the guard, used up in the arm.
fn linear(o: Option<Fd>) -> u8 {
    match o {
        Some(fd) if fd.n > 3 => close(fd) + 100,
        Some(fd) => close(fd),
        None => 0,
    }
}

// What's matched is found through `s` and `s.r`, which no guard may point
// elsewhere; what else is behind `s` a guard can change, and the arm can
// point `s.r` elsewhere, as can the next time round a loop.
#[derive(Discard)]
struct Shown<'a> { r: &'a Option<u8>, k: u8 }

fn shown<'a>(s: &mut Shown<'a>, b: &'a Option<u8>) -> u8 {
    let mut n = 0u8;
    loop {
        match *s.r {
            None => return n,
            Some(x) if {
                s.k = s.k + 1;
                x > 100
            } => return x,
            Some(y) => {
                n = n + y + s.k;
                s.r = b;
            },
        }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&press(Button::Append(String::from("12")), 0))?;   // expect: 2
    out.line(&press(Button::Append(String::from("1234")), 5))?; // expect: 1000
    out.line(&press(Button::Append(String::from("1")), 5))?;    // expect: 50
    out.line(&press(Button::Clear, 5))?;                        // expect: 0
    out.line(&press(Button::Digit(3), 5))?;                     // expect: 53
    out.line(&press(Button::Digit(30), 5))?;                    // expect: 5
    let mut log = 0u32;
    out.line(&order(Some(3), &mut log))?; // expect: 3
    out.line(&log)?;                      // expect: 23
    log = 0;
    out.line(&order(Some(1), &mut log))?; // expect: 4
    out.line(&log)?;                      // expect: 23
    log = 0;
    out.line(&order(Some(9), &mut log))?; // expect: 2
    out.line(&log)?;                      // expect: 2
    log = 0;
    out.line(&order(None, &mut log))?;    // expect: 1
    out.line(&log)?;                      // expect: 1
    out.line(&chain(Some(4)))?;           // expect: 8
    out.line(&chain(Some(3)))?;           // expect: 30
    out.line(&chain(Some(1)))?;           // expect: 1
    out.line(&dropped(Some(3)))?;         // expect: 7
    out.line(&dropped(Some(1)))?;         // expect: 0
    out.line(&countdown(Some(3)))?;       // expect: 3
    out.line(&either((7, 0)))?;           // expect: 7
    out.line(&either((0, 3)))?;           // expect: 3
    out.line(&nested(Some(1), Some(2)))?; // expect: 1
    out.line(&nested(Some(9), Some(2)))?; // expect: 2
    out.line(&nested(Some(3), None))?;    // expect: 3
    let mut o = Some(5u8);
    through(&mut o);
    through(&mut o);
    out.line(&o.unwrap_or(9))?;               // expect: 1
    out.line(&leaves(Some(9)).unwrap_or(0))?; // expect: 1
    out.line(&leaves(Some(1)).unwrap_or(0))?; // expect: 0
    let mut l = List::new();
    l.push(3u8);
    out.line(&first(&Some(l)))?;           // expect: 3
    out.line(&linear(Some(Fd { n: 5 })))?; // expect: 105
    out.line(&linear(Some(Fd { n: 1 })))?; // expect: 1
    let (a, b) = (Some(4u8), None);
    out.line(&shown(&mut Shown { r: &a, k: 0 }, &b))?; // expect: 5
    Ok(())
}
