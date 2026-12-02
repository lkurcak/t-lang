// An ordered map (docs/111): what's put in is found, in order, and what's
// taken out is gone; taking out and looking up neither allocate nor panic.
use alloc::map::Map;
use core::fmt::Display;
use alloc::string::String;

/// Looking up says no effects.
fn price(m: &Map<String, u32>, name: &str) -> u32 with {} {
    match m.get(name) {
        Some(p) => *p,
        None => 0,
    }
}

/// Neither does taking out.
fn cheapest(m: &mut Map<u32, u32>) -> Option<(u32, u32)> with {} { m.pop_first() }

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut m: Map<u32, u32> = Map::new();
    out.line(&f"{m:?} {m.len()} {m.is_empty()}")?; // expect: {} 0 true
    let a = m.insert(3, 30);
    let b = m.insert(1, 10);
    let c = m.insert(2, 20);
    let d = m.insert(3, 33);
    out.line(&f"{a:?} {b:?} {c:?} {d:?}")?; // expect: None None None Some(30)
    out.line(&f"{m:?} {m.len()}")?;         // expect: {1: 10, 2: 20, 3: 33} 3
    out.line(&f"{m.get(&2):?} {m.get(&4):?} {m.contains_key(&1)}")?; // expect: Some(20) None true
    let kv = m.get_key_value(&3);
    out.line(&f"{kv:?}")?; // expect: Some((3, 33))
    match m.get_mut(&1) {
        Some(v) => *v = *v + 1,
        None => {}
    }
    let (f, l) = (m.first_key_value(), m.last_key_value());
    out.line(&f"{f:?} {l:?}")?; // expect: Some((1, 11)) Some((3, 33))
    for (k, v) in &m {
        f"[{k}={v}]".fmt(&mut out)?;
    }
    out.line(";")?; // expect: [1=11][2=20][3=33];
    let mut total: u32 = 0;
    for v in m.values() {
        total = total + *v;
    }
    let mut keys: u32 = 0;
    for k in m.keys() {
        keys = keys * 10 + *k;
    }
    out.line(&f"{total} {keys}")?; // expect: 64 123
    let r = m.remove(&2);
    let s = m.remove(&2);
    out.line(&f"{r:?} {s:?} {m:?}")?; // expect: Some(20) None {1: 11, 3: 33}
    let e = m.remove_entry(&3);
    out.line(&f"{e:?} {m:?}")?; // expect: Some((3, 33)) {1: 11}
    let p = cheapest(&mut m);
    let q = cheapest(&mut m);
    out.line(&f"{p:?} {q:?} {m.is_empty()}")?; // expect: Some((1, 11)) None true

    // Many keys: in order, whatever order they went in.
    let mut i: u32 = 0;
    while i < 500 {
        m.insert(i * 7 % 500, i);
        i = i + 1;
    }
    let mut prev: u32 = 0;
    let mut sorted = true;
    for (n, k) in m.keys().enumerate() {
        if n > 0 && *k <= prev {
            sorted = false;
        }
        prev = *k;
    }
    let (lo, hi) = (m.pop_first(), m.pop_last());
    out.line(&f"{m.len()} {sorted} {lo:?} {hi:?}")?; // expect: 498 true Some((0, 0)) Some((499, 357))
    let mut j: u32 = 0;
    while j < 500 {
        if j % 2 == 0 {
            m.remove(&j);
        }
        j = j + 1;
    }
    out.line(&f"{m.len()} {m.get(&7):?} {m.get(&8):?}")?; // expect: 249 Some(1) None

    // Counting words, and finding them by `&str`.
    let mut words: Map<String, u32> = Map::new();
    for w in "to be or not to be".split_whitespace() {
        *words.entry(String::from(w)).or_insert(0) += 1;
    }
    let made = words.entry(String::from("is")).or_insert_with(|| 7);
    *made = *made + 1;
    {
        let e = words.entry(String::from("or"));
        out.line(e.key())?; // expect: or
    }
    out.line(&f"{words:?}")?; // expect: {"be": 2, "is": 8, "not": 1, "or": 1, "to": 2}
    let (to, so) = (price(&words, "to"), price(&words, "so"));
    out.line(&f"{to} {so}")?; // expect: 2 0

    // Equal if they hold the same.
    let mut x: Map<u8, u8> = Map::new();
    let mut y: Map<u8, u8> = Map::new();
    x.insert(1, 2);
    x.insert(3, 4);
    y.insert(3, 4);
    out.line(&f"{x == y}")?; // expect: false
    y.insert(1, 2);
    out.line(&f"{x == y}")?; // expect: true
    y.insert(1, 5);
    out.line(&f"{x == y}") // expect: false
}
