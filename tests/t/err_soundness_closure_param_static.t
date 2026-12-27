// What a closure needs to live for ever is asked of the function's own `T`.
fn keep<T: 'static + Discard>(x: T) with {} {
    let _ = x;
}

fn f<T: Discard>(x: T) with {} {
    let c = move || keep(x);
    c()
}

fn main() {}
// error: the type parameter `T` may not live long enough
