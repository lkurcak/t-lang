// The same as `err_effects_in_themselves.t`, where the type of what's given
// says what its calls may do at most: that ends it.
fn again<F: Fn() + Discard>(f: F) -> impl Fn() with F::e + Discard { move || f() }

fn f(n: u64) {
    let g = again(move || if n > 0 { f(n - 1) });
    g();
}

// Of an associated effect too, which stays what it is in types.
fn two<F: Fn() + Discard>(_f: F) -> impl Iterator<Item: Discard, e = {}> + Discard {
    (0..2u64).map(|x| x)
}

fn k(n: u64) -> bool { two(|| { let _v = k(n); }).next().is_some() }

// And of a generic function, where what calls of the `G` do is said in two ways
// where it's in a type: as itself, and as a set of it alone.
fn each<G: Fn() + Discard + Copy>(n: u64, g: G) {
    for _x in two(move || if n > 0 { each(n - 1, g) }) { g(); }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    f(3);
    each(3, || ());
    out.line(&k(3))?; // expect: true
    Ok(())
}
