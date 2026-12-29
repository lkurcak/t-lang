// `go` may panic unless what `again` does is to panic: if it may, it
// can't, and if it can't, it may. A round keeps what the last ones found,
// so this ends, with an `again` that says more than it does
// (`Projections::revealed`).
trait May {}
impl May for fn() -> i64 with panic {}

trait Go {
    effect e;
    fn go(self) -> i64 with Self::e;
}

#[derive(Discard)]
struct W<F> { f: F }

impl<F: Discard> Go for W<F> {
    effect e = panic unless F: May;
    fn go(self) -> i64 with panic unless F: May { 1 }
}

fn within() -> impl Fn(i64) -> i64 + Discard {
    |d: i64| if d > 3 { 2 } else { (W { f: again }).go() }
}

fn again() -> i64 { within()(7) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(within()(2))?; // expect: 1
    out.line(again())       // expect: 2
}
