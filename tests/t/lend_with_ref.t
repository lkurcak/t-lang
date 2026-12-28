// A reference to a `String` is one to a `str` where that's wanted, and one to
// a `List` is one to a slice: it's given to `as_str`, `as_slice` or
// `as_mut_slice`, which say how long what they lend is, so `s[2]` needs no
// check. Behind more references and boxes too.
use alloc::boxed::Box;
use alloc::list::List;
use alloc::map::Map;
use alloc::string::String;

#[derive(Discard)]
struct Name<'a> { text: &'a str }

#[derive(Discard)]
struct Owner { name: String }

impl Owner {
    fn name(&self) -> &str { &self.name }
}

fn count(s: &str) -> usize { s.len() }

fn third(s: { s: &[i64] | s.len() == 3 }) -> i64 with {} { s[2] }

fn first<T>(s: &[T]) -> Option<&T> { s.first() }

fn zero(s: &mut [i64]) {
    for x in s {
        *x = 0;
    }
}

fn pick(b: bool, s: &String) -> &str { if b { s } else { "none" } }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut s = String::from("ab");
    out.line(count(&s))?; // expect: 2
    s.push_str(&String::from("cd"));
    out.line(count(&&s))?; // expect: 4
    out.line(count(&mut s))?; // expect: 4
    let b = Box::new(String::from("box"));
    out.line(count(&b))?; // expect: 3
    let r = "ref";
    out.line(count(&r))?; // expect: 3
    let n = Name { text: &s };
    out.line(n.text)?; // expect: abcd
    let o = Owner { name: String::from("ada") };
    out.line(o.name())?; // expect: ada
    out.line(pick(true, &s))?; // expect: abcd
    out.line("abcd" == &s)?; // expect: true
    let texts: [&str; 2] = [&s, "x"];
    out.line(texts[0])?; // expect: abcd

    let mut m: Map<String, u8> = Map::new();
    m.insert(String::from("k"), 1);
    let k = String::from("k");
    out.line(m.get(&k).is_some())?; // expect: true

    let mut l: List<i64> = List::from_slice(&[1, 2, 3]);
    if l.len() == 3 {
        out.line(third(&l))?; // expect: 3
    }
    match first(&l) {
        Some(x) => out.line(*x)?, // expect: 1
        None => {},
    }
    zero(&mut l);
    out.line(l.len())?; // expect: 3
    let whole: &[i64] = &l;
    out.line(whole.first() == Some(&0)) // expect: true
}
