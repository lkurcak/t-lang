// What calls of `deep` do is said by its type, and that's twice as big with each
// `wrap`: big, but the same each time it's asked, so it has an end. It took
// `t check` two or three times as long with each, 30 seconds for these, to 0.154.1.
fn wrap<F: Fn() + Discard>(f: F) -> impl Fn() + Discard { move || f() }

fn count(n: u8) {
    let deep = wrap(wrap(wrap(wrap(wrap(wrap(wrap(wrap(wrap(wrap(wrap(wrap(|| ()))))))))))));
    deep();
    if n > 0 { count(n - 1) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    count(3);
    out.line(&"done")?; // expect: done
    Ok(())
}
