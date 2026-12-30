//! A generated family of functions that call each other at types made of
//! themselves ("Effects that have themselves in them",
//! docs/24-visibility.md): up to four, each generic over a closure or not,
//! that returns nothing, a number, an `impl Fn()` or an `impl Iterator`, made
//! of closures that call one of them again, given to functions that hold a
//! closure in another's type, twice, or behind bounds that say what it does
//! or don't. Some say `with {}`, and so does `main`; and a closure in some
//! programs panics.
//!
//! What's asked of each is that `t check` ends, by accepting it or by an
//! error, in a time limit; and that what's accepted runs with no `panic` in
//! it, as `main` says. The first is what the family is for: by 0.154.1, 79 of
//! these 404 programs weren't done after 20 seconds, most as the effects of
//! the functions had themselves in them, and no set is the least that does. The second is what cutting that short could break: a
//! `panic` that's in what was left out.
//!
//! They're random, each of a seed that's said, as what goes round does so where
//! nobody would write it: once every program written by hand for this ended,
//! ten of 4,000 random ones still didn't.

use crate::cores::on_all_cores;
use std::panic::catch_unwind;
use std::sync::mpsc;
use std::time::Duration;

/// What holds a closure, and what its calls are said to do.
const HELPERS: &str = "\
fn wrap<F: Fn() + Discard>(f: F) -> impl Fn() + Discard { move || f() }
fn said<F: Fn() + Discard>(f: F) -> impl Fn() with F::e + Discard { move || f() }
fn both<F: Fn() + Discard, G: Fn() + Discard>(f: F, g: G) -> impl Fn() + Discard {
    move || { f(); g(); }
}
fn each<F: Fn() + Discard>(f: F) -> impl Iterator<Item = ()> + Discard {
    (0..2u64).map(move |_x| f())
}
fn numbers<F: Fn() + Discard>(f: F) -> impl Iterator<Item = u64, e = {}> + Discard {
    let _f = f;
    (0..2u64).map(|x| x)
}
fn call<F: Fn() + Discard>(f: F) { f() }
fn hold<T: Discard>(t: T) -> impl Fn() + Discard { move || { let _u = &t; } }
fn quiet<F: Fn() with {} + Discard>(f: F) -> impl Fn() with {} + Discard { move || f() }
fn most<F: Fn() with panic + Discard>(f: F) -> impl Fn() with panic + Discard { move || f() }
";

/// What a function returns.
#[derive(Clone, Copy, PartialEq)]
enum Gives {
    Nothing,
    Number,
    Closure,
    Quiet,
    Most,
    Items,
}

impl Gives {
    fn written(self) -> &'static str {
        match self {
            Gives::Nothing => "",
            Gives::Number => "-> u64 ",
            Gives::Closure => "-> impl Fn() + Discard ",
            Gives::Quiet => "-> impl Fn() with {} + Discard ",
            Gives::Most => "-> impl Fn() with panic + Discard ",
            Gives::Items => "-> impl Iterator<Item = ()> + Discard ",
        }
    }
}

/// The random numbers of a seed (SplitMix64).
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }

    /// One in `n`.
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// A program being made: its functions, each with whether it's generic,
/// what it gives, and whether it says `with {}`; and whether some closure in
/// it may panic.
struct Maker {
    random: Random,
    fns: Vec<(bool, Gives, bool)>,
    panics: bool,
}

impl Maker {
    /// A call of one of the functions, where `n > 0`, in one that's
    /// `generic`, with a closure inside `depth` others for a generic one.
    fn call(&mut self, generic: bool, depth: usize) -> (Gives, String) {
        let i = self.random.below(self.fns.len());
        let (takes, gives, _) = self.fns[i];
        let more = match takes {
            true => format!(", {}", self.closure(generic, depth + 1)),
            false => String::new(),
        };
        (gives, format!("f{i}(n - 1{more})"))
    }

    /// A statement that uses `value`, of what's `gives`.
    fn used(&mut self, gives: Gives, value: &str) -> String {
        match gives {
            Gives::Nothing => format!("{value};"),
            Gives::Number => format!("let _u = {value};"),
            Gives::Closure | Gives::Quiet | Gives::Most => match self.random.below(3) {
                0 => format!("{value}();"),
                1 => format!("let _c = {value};"),
                _ => format!("let c = {value}; c(); c();"),
            },
            Gives::Items => match self.random.below(3) {
                0 => format!("let _i = {value}.next().is_some();"),
                1 => format!("for _x in {value} {{}}"),
                _ => format!("let _i = {value};"),
            },
        }
    }

    /// A closure, or the one a `generic` function is given.
    fn closure(&mut self, generic: bool, depth: usize) -> String {
        if generic && self.random.one_in(4) {
            return "g".to_string();
        }
        if self.panics && self.random.one_in(8) {
            return "|| panic(\"it did\")".to_string();
        }
        if depth > 3 || self.random.one_in(5) {
            return "|| ()".to_string();
        }
        let (gives, value) = self.call(generic, depth);
        let used = self.used(gives, &value);
        format!("move || {{ if n > 0 {{ {used} }} }}")
    }

    fn statement(&mut self, generic: bool) -> String {
        if self.random.one_in(3) {
            let (gives, value) = self.call(generic, 0);
            return format!("if n > 0 {{ {} }}", self.used(gives, &value));
        }
        let f = self.closure(generic, 0);
        let holds = self.random.of(&[
            "wrap", "wrap", "wrap", "said", "each", "numbers", "call", "hold", "quiet", "most",
            "both",
        ]);
        let made = match holds {
            "both" => format!("both({f}, {})", self.closure(generic, 1)),
            _ => format!("{holds}({f})"),
        };
        match holds {
            "call" => format!("{made};"),
            "each" | "numbers" => self.used(Gives::Items, &made),
            _ if self.random.one_in(3) => {
                let again = self.random.of(&["wrap", "said", "hold"]);
                self.used(Gives::Closure, &format!("{again}({made})"))
            }
            _ => self.used(Gives::Closure, &made),
        }
    }

    /// What a function ends with, for what it `gives`.
    fn given(&mut self, gives: Gives) -> String {
        match gives {
            Gives::Nothing => String::new(),
            Gives::Number => "n".to_string(),
            Gives::Closure if self.random.one_in(2) => format!("wrap({})", self.closure(false, 0)),
            Gives::Closure | Gives::Quiet | Gives::Most => self.closure(false, 0),
            Gives::Items => format!("each({})", self.closure(false, 0)),
        }
    }
}

/// The program of `seed`.
fn program(seed: u64) -> String {
    let mut random = Random(seed.wrapping_mul(0x2545_f491_4f6c_dd1d));
    let fns = (0..1 + random.below(4))
        .map(|_| {
            let gives = random.of(&[
                Gives::Nothing,
                Gives::Nothing,
                Gives::Closure,
                Gives::Closure,
                Gives::Items,
                Gives::Number,
                Gives::Quiet,
                Gives::Most,
            ]);
            (random.one_in(4), gives, random.one_in(7))
        })
        .collect();
    let panics = random.one_in(2);
    let mut m = Maker {
        random,
        fns,
        panics,
    };
    let mut out = HELPERS.to_string();
    for (i, (generic, gives, says)) in m.fns.clone().into_iter().enumerate() {
        let statements: Vec<String> = (0..m.random.below(3))
            .map(|_| m.statement(generic))
            .collect();
        let (of, takes) = match generic {
            true => ("<G: Fn() + Discard + Copy>", ", g: G"),
            false => ("", ""),
        };
        let with = if says { "with {} " } else { "" };
        out += &format!(
            "fn f{i}{of}(n: u64{takes}) {}{with}{{\n    {}\n    {}\n}}\n",
            gives.written(),
            statements.join("\n    "),
            m.given(gives),
        );
    }
    let calls: Vec<String> = (m.fns.clone().into_iter().enumerate())
        .map(|(i, (generic, gives, _))| {
            let value = format!("f{i}(2{})", if generic { ", || ()" } else { "" });
            m.used(gives, &value)
        })
        .collect();
    out + &format!("fn main() with {{}} {{\n    {}\n}}\n", calls.join("\n    "))
}

/// How long one may take: each takes less than a tenth of a second.
const LONG: Duration = Duration::from_secs(60);

#[derive(Debug)]
enum Verdict {
    /// The first line of the error.
    Refused(String),
    /// It ran, and ended, or ran out of the stack or of steps, which is no
    /// effect.
    Ran,
    /// It panicked, though it says it doesn't, or `t` did.
    Broke(String),
    /// It's not done.
    Endless,
}

fn verdict(src: &str) -> Verdict {
    let (tx, rx) = mpsc::channel();
    let src = src.to_string();
    let work = move || {
        let said = catch_unwind(|| {
            let checked = t_lang::check_source(&src);
            let program = match checked.result {
                Ok(p) => p,
                Err(e) => return Verdict::Refused(e.message),
            };
            let mut terminal = t_lang::interp::Captured::default();
            match t_lang::interp::run(&program.lower(), &mut terminal) {
                Err(e) if !e.message.contains("stack overflow") => Verdict::Broke(e.message),
                _ => Verdict::Ran,
            }
        });
        let said = said.unwrap_or_else(|panic| {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()));
            Verdict::Broke(why.unwrap_or_default())
        });
        let _ = tx.send(said);
    };
    // One that's never done is left to run: the test's end ends it.
    std::thread::Builder::new()
        .stack_size(t_lang::CHECK_STACK_SIZE)
        .spawn(work)
        .expect("a thread");
    rx.recv_timeout(LONG).unwrap_or(Verdict::Endless)
}

/// How many are tried, of the first seeds. 0.154.2 was tried with 8,000.
const PROGRAMS: u64 = 400;

/// And those of the 8,000 that take longest where only a part of what ends
/// them is there: with no limit on how big an effect is, or with what a
/// projection stands for worked out twice for each it's in.
const HARDEST: [u64; 4] = [3407, 4303, 4634, 7568];

/// Checking each ends, and what's accepted does what it says. And the family
/// is what it says it is: some of each answer.
#[test]
fn effects_in_themselves_end() {
    let seeds: Vec<u64> = (0..PROGRAMS).chain(HARDEST).collect();
    let verdicts = on_all_cores(&seeds, |&s| verdict(&program(s)));
    let off: Vec<String> = (seeds.iter().zip(&verdicts))
        .filter_map(|(&s, v)| match v {
            Verdict::Broke(why) => Some(format!("seed {s}: broke: {why}\n{}", program(s))),
            Verdict::Endless => Some(format!("seed {s}: not done\n{}", program(s))),
            Verdict::Refused(_) | Verdict::Ran => None,
        })
        .collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    let refused = |what: &str| {
        let is = |v: &&Verdict| matches!(v, Verdict::Refused(e) if e.contains(what));
        verdicts.iter().filter(is).count()
    };
    let ran = verdicts
        .iter()
        .filter(|v| matches!(v, Verdict::Ran))
        .count();
    let counts = [
        ran,
        refused("which would have themselves in them"),
        refused("polymorphic recursion"),
        refused("panic"),
    ];
    assert!(counts.iter().all(|&n| n >= 10), "{counts:?}");
}

/// And a function may do as many things as it likes, each once: 300 calls of
/// what's made of as many closures are 300 effects, which was over a limit
/// that was there to end what has none, to 0.154.1.
#[test]
fn many_effects_check() {
    let calls = "    wrap(|| ())();\n".repeat(300);
    let src = format!("{HELPERS}fn f() {{\n{calls}}}\nfn main() {{ f(); }}\n");
    assert!(matches!(verdict(&src), Verdict::Ran), "{:?}", verdict(&src));
}
