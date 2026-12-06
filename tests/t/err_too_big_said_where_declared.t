// A struct too big is said where it's declared, after its fields, which
// each fit, and before where it's used.
#[allow(dead_code)]
#[derive(Discard)]
struct Big { a: [u8; 2000000000], b: [u8; 2000000000] }

fn main() {
    let _b: Option<&Big> = Option::None;
}
// error: err_too_big_said_where_declared.t:5:8
