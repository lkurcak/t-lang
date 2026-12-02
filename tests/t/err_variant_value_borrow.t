// What a variant's function makes borrows what it's given.
use alloc::string::String;

#[derive(Copy, Discard)]
enum Tok<'a> { Word(&'a str) }

fn main() with alloc {
    let f = Tok::Word;
    let mut keep = f("kept");
    {
        let s = String::from("x");
        keep = f(s.as_str());
    }
    let Tok::Word(_w) = keep;
}
// error: `s` doesn't live long enough
