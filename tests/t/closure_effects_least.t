// What `again` does depends on which impl `go` is by, and that on what
// `again` does: with `panic`, it isn't `Small`, so it may allocate too. The
// copies say both (lemma V3 of docs/06c.1-opaque-types.md).
trait Small {}
impl Small for fn() -> i64 with {} {}

trait Go {
    effect e;
    fn go(self) -> i64 with Self::e;
}

#[derive(Discard)]
struct W<F> { f: F }

impl<F: Discard> Go for W<F> {
    effect e = alloc unless F: Small;
    fn go(self) -> i64 with alloc unless F: Small { 1 }
}

fn within() -> impl Fn(i64) -> i64 + Discard {
    |d: i64| if d > 3 { panic("more than three") } else { (W { f: again }).go() }
}

fn again() -> i64 { within()(7) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(within()(2)) // expect: 1
}
