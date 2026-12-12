// A `where` clause bounds a type parameter, `Self`, or an associated type
// of one. Of a struct it said "unknown type `W`", as what the names in a
// `where` clause mean was never worked out (retrospective 28).
struct W<T> {
    v: T,
}

trait Two {
    fn two(&self) -> u8;
}

fn two<T>(w: &W<T>) -> u8 where W<T>: Two {
    w.two()
}

fn main() {}
// error: a `where` clause can only bound a type parameter, `Self`, or an associated type of one, not `W<T>`
