// A variant with fields, written without them, is the function that makes
// it: a value of a function type, as a function's name is (docs/110).
use alloc::list::List;
use alloc::string::String;
use core::num::ParseIntError;

#[derive(Copy, Debug, Discard, Eq)]
enum Op { Add(u8), Mul(u8), Pair(u8, bool), Stop }

#[derive(Discard)]
enum Failure { Bad(ParseIntError), Short }

#[derive(Copy, Debug, Discard)]
enum Tok<'a> { Word(&'a str), Num(u64) }

#[derive(Discard)]
enum Named { It(String) }

mod shapes {
    #[derive(Copy, Debug, Discard)]
    pub enum Shape { Square(u8) }
}

use shapes::Shape;

fn apply(f: fn(u8) -> Op, x: u8) -> Op { f(x) }

fn parse(s: &str) -> Result<u8, Failure> {
    let n = s.parse::<u8>().map_err(Failure::Bad)?;
    match n {
        0 => Err(Failure::Short),
        n => Ok(n),
    }
}

// What the words of `s` are, each borrowed from it.
fn words<'a>(s: &'a str) -> List<Tok<'a>> with alloc {
    let mut out = List::new();
    for t in s.split_whitespace().map(Tok::Word) {
        out.push(t);
    }
    out
}

fn quiet() -> Option<Option<u8>> with {} { Some(3u8).map(Some) }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    // Named with its enum, or as `use` brought it in.
    let f = Op::Add;
    out.line(&f"{f(1):?}")?;                   // expect: Add(1)
    out.line(&f"{Some(2u8).map(Op::Mul):?}")?; // expect: Some(Mul(2))
    out.line(&f"{Some(4u8).map(Some):?}")?;    // expect: Some(Some(4))
    let r: Result<u8, u8> = Err(5);
    out.line(&f"{r.map_err(Some):?}")?; // expect: Err(Some(5))
    // Of a function type: two join, and one goes where one is wanted.
    let c = os.args.len() == 0;
    let g = if c { Op::Add } else { Op::Mul };
    out.line(&f"{g(6):?}")?; // expect: Add(6)
    let h: fn(u8) -> Op = Op::Mul;
    out.line(&f"{h(7):?}")?;              // expect: Mul(7)
    out.line(&f"{apply(Op::Add, 8):?}")?; // expect: Add(8)
    // Of several fields.
    let p = Op::Pair;
    out.line(&f"{p(9, true):?}")?; // expect: Pair(9, true)
    // With its type arguments.
    let s = Option::<u16>::Some;
    out.line(&f"{s(10):?}")?; // expect: Some(10)
    // Of a field that borrows.
    let ws = words("a bc");
    out.line(&ws.len())?; // expect: 2
    match ws.get(1) {
        Some(Tok::Word(w)) => out.line(w)?, // expect: bc
        _ => out.line("none")?,
    }
    out.line(&f"{Some(11u64).map(Tok::Num):?}")?; // expect: Some(Num(11))
    // Of a field that's moved in.
    let named = Named::It;
    let Named::It(n) = named(String::from("twelve"));
    out.line(&n)?; // expect: twelve
    // In another module.
    out.line(&f"{Some(13u8).map(shapes::Shape::Square):?}")?; // expect: Some(Square(13))
    out.line(&f"{Some(14u8).map(Shape::Square):?}")?;         // expect: Some(Square(14))
    // A local enum.
    #[derive(Copy, Debug, Discard)]
    enum Local { One(u8) }
    out.line(&f"{Some(15u8).map(Local::One):?}")?; // expect: Some(One(15))
    // A `?` after turning an error into the program's own.
    let (good, bad) = (parse("16"), parse("x"));
    out.line(&f"{good.is_ok()} {bad.is_err()}")?; // expect: true true
    out.line(&f"{quiet():?}")?;                   // expect: Some(Some(3))
    // A variant without fields is still a value of its enum.
    out.line(&f"{Op::Stop == Op::Stop}")?; // expect: true
    Ok(())
}
