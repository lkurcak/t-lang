// What a variant's function is given is moved into it.
use alloc::string::String;

#[derive(Discard)]
enum Named { It(String) }

fn main() with alloc {
    let s = String::from("x");
    let f = Named::It;
    let _n = f(s);
    let _t = s;
}
// error: use of moved value `s`
