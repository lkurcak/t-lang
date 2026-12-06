// Which functions have their effects inferred together goes by what each
// name in a body means, not by how it's spelled. A function given as a
// value, `l.iter().map(half)`, keeps what it gives only outside its own
// group, so a variable named as some function must not put its function in
// that one's (0.132.3). Each function given as a value below has a name
// that's its caller's, or one of a function nested in its caller, and
// means something else.

/// A variable named as a function nested in the caller.
fn half(n: &u8) -> { r: u8 | r < 128 } {
    let step = *n / 2;
    step
}

fn nested(l: &[u8]) -> u8 with {} {
    fn step() -> u8 { 1 }
    let mut s: u8 = step();
    for v in l.iter().map(half) {
        s = v + 100;
    }
    s
}

/// A variable named as the caller.
fn third(n: &u8) -> { r: u8 | r < 86 } {
    let by_let = *n / 3;
    by_let
}

fn by_let(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(third) {
        s = v + 150;
    }
    s
}

/// A parameter.
fn fourth(by_param: &u8) -> { r: u8 | r < 64 } { *by_param / 4 }

fn by_param(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(fourth) {
        s = v + 150;
    }
    s
}

/// A pattern's variable, in a `match` and in an `if let`.
fn fifth(n: &u8) -> { r: u8 | r < 52 } {
    let known = if let Some(by_if_let) = Some(*n / 5) { by_if_let } else { 0 };
    match Some(known) {
        Some(by_pattern) => by_pattern,
        None => 0,
    }
}

fn by_pattern(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(fifth) {
        s = v + 200;
    }
    s
}

fn by_if_let(l: &[u8]) -> u8 { by_pattern(l) }

/// A closure's parameter, and a `for`'s variable.
fn sixth(n: &u8) -> { r: u8 | r < 43 } {
    let over = |by_closure: u8| by_closure / 6;
    for by_for in [*n] {
        return over(by_for);
    }
    0
}

fn by_closure(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(sixth) {
        s = v + 210;
    }
    s
}

fn by_for(l: &[u8]) -> u8 { by_closure(l) }

/// A nested function named as the caller, which calls itself, with a
/// parameter named as another caller.
fn seventh(n: &u8) -> { r: u8 | r < 37 } {
    fn by_nested(by_its_param: u8, again: bool) -> { r: u8 | r < 37 } {
        if again { by_nested(by_its_param, false) } else { by_its_param / 7 }
    }
    by_nested(*n, true)
}

fn by_nested(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(seventh) {
        s = v + 219;
    }
    s
}

fn by_its_param(l: &[u8]) -> u8 { by_nested(l) }

// A path names one function: `deep::by_path` isn't the `by_path` here,
// which gives `ninth` as a value.
mod deep {
    pub fn by_path(n: u8) -> { r: u8 | r < 29 } { n / 9 }
}

fn ninth(n: &u8) -> { r: u8 | r < 29 } { deep::by_path(*n) }

fn by_path(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(ninth) {
        s = v + 227;
    }
    s
}

#[derive(Discard)]
struct Bag { items: [u8; 2] }

impl Bag {
    /// A method, which a plain name never is: `tenth` calls the function.
    fn by_plain(&self) -> u8 {
        let mut s: u8 = 0;
        for v in self.items.iter().map(tenth) {
            s = v + 230;
        }
        s
    }

    fn by_method(&self) -> { r: u8 | r < 24 } with {} { self.items[0] / 11 }
}

fn by_plain(n: u8) -> { r: u8 | r < 26 } { n / 10 }

fn tenth(n: &u8) -> { r: u8 | r < 26 } { by_plain(*n) }

/// And a function, which a method's name never is: `eleventh` calls the
/// method.
fn eleventh(n: &u8) -> { r: u8 | r < 24 } { (Bag { items: [*n, 0] }).by_method() }

fn by_method(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(eleventh) {
        s = v + 232;
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    let l = [7u8, 255];
    out.line(&nested(&l))?;                    // expect: 227
    out.line(&by_let(&l))?;                    // expect: 235
    out.line(&by_param(&l))?;                  // expect: 213
    out.line(&by_if_let(&l))?;                 // expect: 251
    out.line(&by_for(&l))?;                    // expect: 252
    out.line(&by_its_param(&l))?;              // expect: 255
    out.line(&by_path(&l))?;                   // expect: 255
    out.line(&(Bag { items: l }).by_plain())?; // expect: 255
    out.line(&by_method(&l))?;                 // expect: 255
    Ok(())
}
