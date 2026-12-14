// `filter` throws away what its predicate says no to, so it's only for an
// `Option` of what's `Discard`.
struct Fd { n: i64 }

fn close(fd: Fd) -> i64 {
    let Fd { n } = fd;
    n
}

fn main() {
    let _ = match Some(Fd { n: 1 }).filter(|fd| fd.n > 3) {
        Some(fd) => close(fd),
        None => 0,
    };
}
// error: `Option<T>::filter` needs its `T` to implement `Discard`, and `Fd` doesn't
