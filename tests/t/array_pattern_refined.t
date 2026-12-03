// What an array's pattern takes out has what its elements' type says, as
// `a[1]` does, and what's known of every element (retrospective 23: `y`
// wasn't known to be below 3, and a sum of what `[1, 2, 3]` held could
// overflow).
fn below(a: [{ v: u8 | v < 3 }; 2]) -> { r: u8 | r < 3 } with {} {
    let [_, y] = a;
    y
}

fn sum() -> i64 with {} {
    let [x, y, z] = [1i64, 2, 3];
    x + y + z
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&below([0, 2]))?; // expect: 2
    out.line(&sum())           // expect: 6
}
