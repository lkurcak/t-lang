// What this gives is asked before what its lifetimes are, which stopped `t
// check` from 0.75.0 or before to 0.154.1: "relating `_` to `_`".
fn main() {
    let _f = || &None;
}
// error: cannot infer `T` for this use of `core::option::Option`; nothing here says what it is, so write it, as in `core::option::Option::<i64>::None`, or annotate where the result goes
