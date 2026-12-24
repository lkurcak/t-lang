// `ends` and `by` are names as well, everywhere a name can be.
struct Rope { ends: u32, by: u32 }

fn ends(by: u32) -> u32 with {} ends by by {
    if by == 0 { 0 } else { ends(by - 1) }
}

fn length(ends: u32, by: u32) -> u32 with panic ends {
    let mut n = 0;
    let mut by = by;
    while by > ends ends by by {
        by -= 1;
        n += 1;
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let Rope { ends: a, by } = Rope { ends: 3, by: 7 };
    out.line(&length(a, by))?; // expect: 4
    out.line(&ends(5))?;       // expect: 0
    Ok(())
}
