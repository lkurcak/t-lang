// A loop whose measure doesn't go down each time round, each way that it
// may not (docs/138-ends.md, lemma E2), in a function that says it ends or
// one that doesn't.
fn over_the_step(n: u64) with {} ends {
    let mut i = 0;
    while i < n invariant i <= n ends by n - i {
        if i == 7 {
            continue;
        }
        i += 1;
    }
}
fn on_one_side(n: u64, up: bool) with {} {
    let mut i = 0;
    while i < n invariant i <= n ends by n - i {
        if up {
            i += 1;
        }
    }
}
// It goes down for ever: past zero.
fn below_zero(n: i32) with panic {
    let mut i = n;
    while i != 0 ends by i {
        i -= 1;
    }
}
fn not_the_first(a: u64, b: u64) with {} {
    let (x, mut y) = (a, b);
    while x > 0 ends by x, y {
        if y == 0 {
            y = 1000;
        } else {
            y -= 1;
        }
    }
}
fn another_x(n: u64) with {} {
    let x = n;
    while x > 0 ends by x {
        let x = 5u64;
        let _ = x;
    }
}
// A function that ends has no loop of which nothing is said.
fn unsaid(n: u64) with {} ends {
    let mut i = n;
    while i > 0 {
        i -= 1;
    }
}
#[derive(Discard)]
struct Down { n: u64 }
impl Iterator for Down {
    type Item = u64;
    effect e = {};
    fn next(&mut self) -> Option<u64> with {} ends { Some(self.n) }
}
fn no_bound(d: &mut Down) with {} ends {
    for _x in d {}
}
fn no_bound_by_value(d: Down) with {} ends {
    let d = d;
    for _x in d {}
}
fn main() {}
// error: can't prove `n - i`, which the loop ends by, goes down each time round
// error: can't prove `n - i`, which the loop ends by, goes down each time round
// error: can't prove `i`, which the loop ends by, goes down each time round
// error: can't prove `x, y`, which the loop ends by, goes down each time round
// error: can't prove `x`, which the loop ends by, goes down each time round
// error: `unsaid` says it `ends`, but this loop may not: say what gets smaller each time round, `ends by ..`, last before its body
// error: `no_bound` says it `ends`, but this loop may not: say what gets smaller each time round, `ends by ..`, last before its body
// error: `no_bound_by_value` says it `ends`, but this loop may not: say what gets smaller each time round, `ends by ..`, last before its body
