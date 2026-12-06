// What's known of a type with a function in it doesn't wait for what the
// function may do. A function's effects are inferred with those of the
// functions that call it and it calls, its group, and until they are a
// type it's in has effects still to come: they make no values, and each
// impl below is the type's whatever they turn out to be (0.132.3, lemma E1
// of docs/82-item-invariants.md). Each pair of functions below is a group.

/// What a function given as a value gives.
fn half(n: &u8) -> { r: u8 | r < 128 } {
    if *n == 255 { total(&[2]) / 2 } else { *n / 2 }
}

fn total(l: &[u8]) -> u8 {
    let mut s: u8 = 0;
    for v in l.iter().map(half) {
        s = v + 100;
    }
    s
}

/// The same, where a name alone makes the group: a variable named as a
/// function nested in the caller (retrospective 27).
fn third(n: &u8) -> { r: u8 | r < 86 } {
    let step = *n / 3;
    step
}

fn nested(l: &[u8]) -> u8 {
    fn step() -> u8 { 1 }
    let mut s: u8 = step();
    for v in l.iter().map(third) {
        s = v + 150;
    }
    s
}

/// What an impl's method says, where its trait's says less.
trait Small {
    fn small(&self) -> u8;
}

#[derive(Discard)]
struct Held<F> { f: F }

impl<F> Small for Held<F> {
    fn small(&self) -> { r: u8 | r < 50 } { 7 }
}

fn held(n: u8) -> u8 {
    if n == 0 { 0 } else { keeps(n - 1) }
}

fn keeps(n: u8) -> u8 {
    let h = Held { f: held };
    let _ = (h.f)(n);
    h.small() + 200
}

/// And an impl's measure, called and in what a type says.
trait Count {
    #[measure]
    fn count(&self) -> u8;
}

#[derive(Discard)]
struct Tally<F> { n: u8, f: F }

impl<F> Count for Tally<F> {
    #[measure]
    fn count(&self) -> u8 { self.n }
}

fn tallied(n: u8) -> u8 {
    if n == 0 { 0 } else { counts(n - 1) }
}

fn first<F>(t: &Tally<F>) -> { r: u8 | r == t.count() } { t.n }

fn counts(n: u8) -> u8 {
    let t = Tally { n: 3, f: tallied };
    let _ = (t.f)(n);
    let c: { c: u8 | c == 3 } = t.count();
    let d: { d: u8 | d == 3 } = first(&t);
    c + d + 190
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    let l = [7u8, 255];
    out.line(&total(&l))?;  // expect: 150
    out.line(&nested(&l))?; // expect: 235
    out.line(&keeps(2))?;   // expect: 207
    out.line(&counts(2))?;  // expect: 196
    Ok(())
}
