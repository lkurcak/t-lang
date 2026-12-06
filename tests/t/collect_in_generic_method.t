// `collect` in a trait impl's generic method, through a closure that holds
// the method's own type parameter. A `FromIterator` with a generic method
// of its own, as Rust's `from_iter`, would be given `collect`'s iterator,
// a type bigger than `K`, by whichever impl that is: a possible
// polymorphic recursion, refused (docs/29). `empty` and `push` are given
// nothing generic, so this checks (D1 of docs/127-collect.md).
use alloc::string::String;

trait Show {
    fn show<K: Copy>(&self, k: K) -> String with alloc;
}

#[derive(Discard)]
struct Grid { cells: [u8; 3] }

impl Show for Grid {
    fn show<K: Copy>(&self, k: K) -> String with alloc {
        self.cells.iter().map(|c| {
            let _k = k;
            if *c > 0 { '#' } else { '.' }
        }).collect()
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&(Grid { cells: [1, 0, 1] }).show(7u8))?; // expect: #.#
    Ok(())
}
