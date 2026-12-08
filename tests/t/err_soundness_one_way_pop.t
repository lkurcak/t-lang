// A list a loop pops from may get shorter: that its length only goes up
// isn't proved where `pop` takes one off, so it's not kept, and what was
// last before the loop may be past the end. Of two values and two times
// round, the second reads `values[1]` of a list of one.
use alloc::list::List;

fn shrink(values: &mut List<u64>, times: &[u8]) -> u64 with alloc {
    if values.len() == 0 {
        return 0;
    }
    let last = values.len() - 1;
    let mut s: u64 = 0;
    for _t in times {
        s = values[last];
        let _ = values.pop();
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut values: List<u64> = List::new();
    values.push(4);
    values.push(7);
    out.line(&shrink(&mut values, &[1, 2]))?;
    Ok(())
}
// error: can't prove `i < self.len()` for argument `i` of `index`
