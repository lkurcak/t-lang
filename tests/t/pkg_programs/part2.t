// The package's second program, with the module `shared` as `main.t` has.
mod shared;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&(shared::answer() + counter::f()))?;
    Ok(())
}
