// The type after `as` is looked up as any other is: an alias, one that a
// `use` brings in, which is a use of it, or one of a block's own.
use wide::Wide;

type Byte = u8;

mod wide {
    pub type Wide = u64;
}

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    type Small = u16;
    let n = 200i32;
    let b = n as Byte;
    let w = b as Wide + 100;
    os.stdout.line(&f"{b} {w} {w as Small}") // expect: 200 300 300
}
