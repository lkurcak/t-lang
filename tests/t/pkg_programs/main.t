// A package of several programs: `main.t`, and `part2.t`, which the
// `t.toml` lists and which reads `shared.t` as its module `shared`, as this
// one does. Its dependencies are the programs' together, so `counter`,
// which only `part2.t` uses, isn't unused here.
mod shared;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&shared::answer())?; // expect: 42
    Ok(())
}
