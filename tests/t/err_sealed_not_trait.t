// No name can start an item, so `sealed` there is the keyword, and only a
// trait can be sealed.
sealed struct S {}

fn main() {}
// error: only a trait can be `sealed`: it says no other package can implement it
