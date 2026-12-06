// An array of two billion bytes is a type like any: whether it has values
// is asked of its element type once, not of each of its elements.
fn first(a: &[u8; 2000000000]) -> u8 {
    let b = a;
    b[0]
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let f = first;
    let _ = f;
    out.line("checked") // expect: checked
}
