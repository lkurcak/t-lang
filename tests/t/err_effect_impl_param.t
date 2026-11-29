// An effect parameter of an impl must be in the impl's type, as nothing
// else says what it is where the impl is used (lemma O6 of
// docs/104-open-fn-bounds.md).
trait Tr {
    fn a(&self) -> i64;
}

#[derive(Discard)]
struct W {}

impl<effect f> Tr for W {
    fn a(&self) -> i64 { 1 }
}

fn main() {}
// error: effect parameter `f` isn't in `W`, so nothing says what it is where the impl is used
