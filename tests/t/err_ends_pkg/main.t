// A function of another package's ends if it says so, and nothing of what it
// ends by is asked of who calls it: it can't lead back, but through what it's
// given.
use walk::{quiet, steps, Step};

#[derive(Discard)]
struct One {}
impl Step for One {
    fn step(&self, n: u64) -> u64 with {} ends {
        if n < 100 { n + 1 } else { n }
    }
}
fn same(n: u64) -> u64 with {} ends by n { steps(&One {}, n) }

#[derive(Discard)]
struct Back {}
impl Step for Back {
    fn step(&self, n: u64) -> u64 with {} ends { steps(self, n) }
}
fn unsaid(n: u64) -> u64 with {} ends { quiet(n) }

fn main() {
    let _ = same(3) + unsaid(3);
}
// error: `step` says it `ends`, but uses the `Step` of a `Back`, which may lead back to `step`, and nothing says what gets smaller there: only a call by a function's name can
// error: `unsaid` says it `ends`, but calls `quiet`, which doesn't say that it does
