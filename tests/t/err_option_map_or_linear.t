// `map_or` throws its default away on `Some`, so what it gives must be
// `Discard`; `map_or_else` makes it only on `None`.
struct Fd { n: i64 }

fn close(fd: Fd) -> i64 {
    let Fd { n } = fd;
    n
}

fn main() {
    let none: Option<i64> = None;
    let _ = close(none.map_or(Fd { n: 7 }, |n| Fd { n }));
}
// error: `Option<T>::map_or` needs its `U` to implement `Discard`, and `Fd` doesn't
