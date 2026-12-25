// `by` is a name as well, wherever a name can be, a statement's first too:
// only a name right after it says it's the word (docs/139-by.md).
fn by(x: u32) -> u32 with {} ends { x }
#[derive(Discard)]
struct Pair { by: u32 }
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    by by(1);
    by(2);
    let mut by = by(3);
    by += 1;
    by;
    let p = Pair { by };
    out.line(&p.by)?; // expect: 4
    by - 1;
    out.line(&(by * 2))?; // expect: 8
    Ok(())
}
