//! Part 2: the largest of the input's numbers. A program the `t.toml` beside
//! it lists, which shares the module `inventory` with part 1.

mod inventory;

use alloc::string::String;

fn main(os: std::Os) -> Result<(), &'static str> {
    let mut out = os.stdout;
    let mut text = String::new();
    let mut input = os.stdin;
    let _ = input.read_to_string(&mut text).map_err(|_| "can't read the input")?;
    let numbers = inventory::numbers(text.as_str()).map_err(|_| "a line isn't a number")?;
    let mut most: u64 = 0;
    for n in numbers.as_slice() {
        if *n > most { most = *n; }
    }
    out.line(&most).map_err(|_| "can't write")?;
    Ok(())
}
