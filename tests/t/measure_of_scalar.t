// A trait's measure of an integer or a `bool`, which its type implements:
// in a refinement, in a struct's measure of its fields, and through a type
// parameter. The interpreter, which works out each refinement it's given,
// said such a measure was the checker's mistake, and of a struct with no
// type parameters, that the trait's measure wasn't one (retrospective 27).
trait Bits {
    #[measure]
    fn bits(&self) -> usize;
}

impl Bits for bool {
    #[measure]
    fn bits(&self) -> usize { 1 }
}

impl Bits for u8 {
    #[measure]
    fn bits(&self) -> usize { 8 }
}

impl Bits for i64 {
    #[measure]
    fn bits(&self) -> usize { 64 }
}

#[derive(Discard)]
struct Flagged { on: bool, n: u8 }

impl Flagged {
    #[measure]
    fn wide(&self) -> usize { self.on.bits() + self.n.bits() }
}

impl Bits for Flagged {
    #[measure]
    fn bits(&self) -> usize { self.on.bits() + self.n.bits() }
}

#[derive(Discard)]
struct Two { f: Flagged, big: i64 }

impl Bits for Two {
    #[measure]
    fn bits(&self) -> usize { self.f.bits() + self.big.bits() }
}

#[derive(Discard where T: Discard)]
struct Wrap<T> { t: T }

impl<T: Bits> Wrap<T> {
    #[measure]
    fn inner(&self) -> usize { self.t.bits() }
}

fn byte(x: { x: u8 | x.bits() == 8 }) -> u8 with {} { x }

fn negative(x: { x: i64 | x.bits() == 64 }) -> i64 with {} { x }

fn wide(f: &Flagged) -> { n: usize | n == f.wide() } with {} { 9 }

fn bits<T: Bits>(t: &T) -> { n: usize | n == t.bits() } with {} { t.bits() }

fn two(t: &Two) -> { n: usize | n == 73 } with {} { bits(t) }

fn inner<T: Bits>(w: &Wrap<T>) -> { n: usize | n == w.inner() } with {} { w.t.bits() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&byte(200))?;                      // expect: 200
    out.line(&negative(-9000000000000000000))?; // expect: -9000000000000000000
    let f = Flagged { on: true, n: 2 };
    out.line(&wide(&f))?;                 // expect: 9
    out.line(&bits(&f))?;                 // expect: 9
    out.line(&bits(&false))?;             // expect: 1
    out.line(&bits(&7u8))?;               // expect: 8
    out.line(&two(&Two { f, big: -1 }))?; // expect: 73
    out.line(&inner(&Wrap { t: 3u8 }))?;  // expect: 8
    out.line(&inner(&Wrap { t: true }))?; // expect: 1
    Ok(())
}
