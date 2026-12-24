fn f(n: u64) with {} ends by old(n) {}
fn main() {}
// error: `old(..)` can only be in a postcondition: `ensures`, or a result's refinement
