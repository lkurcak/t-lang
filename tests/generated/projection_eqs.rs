//! A deterministic family for equality bounds between projections,
//! `B: Layer<Num = A::Num>` (docs/127-collect.md). Code with such a bound
//! gives `b` what `a` makes, so it counts on `B::Num` being `A::Num`; every
//! use must show it is, or what's given is another type. So the bound is
//! put in each place one can be said, with the code that counts on it
//! there; `B`'s impl is given each way an impl can be; and it's used from
//! `main` and from generic functions that say the same, say less, say it
//! of both with a type, or say it through a third. Where `B::Num` is
//! `A::Num` (`u8`), each use that says enough is accepted and run by the
//! interpreter, which must print what `b` makes of `a`'s 200, 50; where
//! it's `u16`, each is refused. They're about what programs mean, so they
//! run on Linux alone.

use t_lang::error::Phase;

/// What checking a program and running it gave: its output, or the
/// error's message if it's refused, or what went wrong running it.
fn verdict(checked: t_lang::Checked, src: &str) -> Result<String, String> {
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(
                e.phase,
                Phase::Type,
                "{src}\n{}",
                e.render_in(&checked.sources)
            );
            return Err(e.message);
        }
    };
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut terminal = t_lang::interp::Captured::default();
        t_lang::interp::run(&program.lower(), &mut terminal).map(|_| terminal.out)
    }));
    match run {
        Ok(Ok(out)) => Ok(String::from_utf8(out).expect("UTF-8")),
        Ok(Err(e)) => Err(format!(
            "accepted, but it failed: {}",
            e.render_in(&checked.sources)
        )),
        Err(_) => Err("accepted, but the interpreter stopped it".to_string()),
    }
}

/// `src` as a program of one file.
fn alone(src: &str) -> Result<String, String> {
    verdict(t_lang::check_source(src), src)
}

/// `main` as a program that depends on a package `lib1` of `lib`.
fn with_lib(main: &str, lib: &str) -> Result<String, String> {
    let read = |p: &std::path::Path| -> std::io::Result<String> {
        match p.to_str() {
            Some("t.toml") => Ok(
                "libraries = [\"std\"]\n\n[dependencies]\nlib1 = { path = \"lib1\" }\n".to_string(),
            ),
            Some("lib1/lib.t") => Ok(lib.to_string()),
            _ => t_lang::no_files(p),
        }
    };
    let checked = t_lang::check_files(std::path::Path::new("main.t"), main, &read);
    verdict(checked, &format!("{lib}\n{main}"))
}

/// The trait, `A`'s type `L8`, whose `Num` is `u8` and which makes 200,
/// and the type of the uses that break the bound, `L16`, whose `Num` is
/// `u16`. `{x}` is where an item is exported, in a library.
const PRELUDE: &str = r#"{x}trait Layer {
    type Num;

    fn make(&self) -> Self::Num;

    fn take(&self, x: Self::Num) -> u8;
}

#[derive(Discard)]
{x}struct L8 { n: u8 }

impl Layer for L8 {
    type Num = u8;

    fn make(&self) -> u8 { 200 }

    fn take(&self, x: u8) -> u8 { x / 2 }
}

{x}fn mk_a() -> L8 { L8 { n: 1 } }

#[derive(Discard)]
{x}struct L16 { n: u8 }

impl Layer for L16 {
    type Num = u16;

    fn make(&self) -> u16 { 60000 }

    fn take(&self, x: u16) -> u8 { if x > 50000 { 9 } else { 8 } }
}

{x}fn mk_lie() -> L16 { L16 { n: 1 } }
"#;

/// How `B: Layer` is given of the type `b` has, where the bound holds:
/// its `items`, the type, and how `b` is made from `mk_b()`, of the
/// items, or the bound-breaking `mk_lie()`.
struct Provider {
    name: &'static str,
    items: &'static str,
    ty: &'static str,
    lie_ty: &'static str,
    make: &'static str,
    /// Are the prelude and `items` another package's?
    lib: bool,
}

const OWN: &str = r#"#[derive(Discard)]
{x}struct L8b { n: u8 }

impl Layer for L8b {
    type Num = u8;

    fn make(&self) -> u8 { 3 }

    fn take(&self, x: u8) -> u8 { x / 4 }
}

{x}fn mk_b() -> L8b { L8b { n: 1 } }
"#;

const PROVIDERS: [Provider; 4] = [
    Provider {
        name: "its own impl",
        items: OWN,
        ty: "L8b",
        lie_ty: "L16",
        make: "let b = MK;",
        lib: false,
    },
    Provider {
        name: "a blanket impl of a generic type, by a bound",
        items: r#"trait Small {}

#[derive(Discard)]
struct S8 { n: u8 }

impl Small for S8 {}

impl Small for L16 {}

#[derive(Discard where T: Discard)]
struct Wrap<T> { x: T }

impl<T: Small> Layer for Wrap<T> {
    type Num = u8;

    fn make(&self) -> u8 { 3 }

    fn take(&self, x: u8) -> u8 { x / 4 }
}

fn mk_b() -> Wrap<S8> { Wrap { x: S8 { n: 1 } } }
"#,
        ty: "Wrap<S8>",
        lie_ty: "L16",
        make: "let b = MK;",
        lib: false,
    },
    Provider {
        name: "an impl for references, whose `Num` is a projection",
        items: r#"#[derive(Discard)]
struct L8b { n: u8 }

impl Layer for L8b {
    type Num = u8;

    fn make(&self) -> u8 { 3 }

    fn take(&self, x: u8) -> u8 { x / 4 }
}

impl<'r, T: Layer> Layer for &'r T {
    type Num = T::Num;

    fn make(&self) -> T::Num { (**self).make() }

    fn take(&self, x: T::Num) -> u8 { (**self).take(x) }
}

fn mk_b() -> L8b { L8b { n: 1 } }
"#,
        ty: "&L8b",
        lie_ty: "&L16",
        make: "let held = MK;\n    let b = &held;",
        lib: false,
    },
    Provider {
        name: "another package's impl",
        items: OWN,
        ty: "L8b",
        lie_ty: "L16",
        make: "let b = MK;",
        lib: true,
    },
];

/// A place the bound is said, with the code there that counts on it: its
/// `items`, and `use_`, what gives `b`'s take of `a`'s make, of values
/// `a` and `b` of types `A` and `B`; `a_bound`, what `A` must be for it.
struct Position {
    name: &'static str,
    items: &'static str,
    use_: &'static str,
    a_bound: &'static str,
}

const POSITIONS: [Position; 10] = [
    Position {
        name: "a function's bounds",
        items: "fn h<A: Layer, B: Layer<Num = A::Num>>(a: &A, b: &B) -> u8 { b.take(a.make()) }",
        use_: "h(&a, &b)",
        a_bound: "Layer",
    },
    Position {
        name: "a function's `where`",
        items: "fn h<A: Layer, B>(a: &A, b: &B) -> u8 where B: Layer<Num = A::Num> { \
                b.take(a.make()) }",
        use_: "h(&a, &b)",
        a_bound: "Layer",
    },
    Position {
        name: "an inherent impl's bounds",
        items: "#[derive(Discard where P: Discard, Q: Discard)]\nstruct H<P, Q> { a: P, b: Q }\n\n\
                impl<P: Layer, Q: Layer<Num = P::Num>> H<P, Q> {\n    \
                fn h(&self) -> u8 { self.b.take(self.a.make()) }\n}",
        use_: "H { a, b }.h()",
        a_bound: "Layer",
    },
    Position {
        name: "a struct's bounds",
        items: "#[derive(Discard where P: Discard, Q: Discard)]\n\
                struct H<P: Layer, Q: Layer<Num = P::Num>> { a: P, b: Q }\n\n\
                impl<P: Layer, Q: Layer<Num = P::Num>> H<P, Q> {\n    \
                fn h(&self) -> u8 { self.b.take(self.a.make()) }\n}",
        use_: "H { a, b }.h()",
        a_bound: "Layer",
    },
    Position {
        name: "a trait impl's bounds",
        items: "trait Run {\n    fn run(&self) -> u8;\n}\n\n\
                #[derive(Discard where P: Discard, Q: Discard)]\nstruct H<P, Q> { a: P, b: Q }\n\n\
                impl<P: Layer, Q: Layer<Num = P::Num>> Run for H<P, Q> {\n    \
                fn run(&self) -> u8 { self.b.take(self.a.make()) }\n}\n\n\
                fn go<R: Run>(r: &R) -> u8 { r.run() }",
        use_: "go(&H { a, b })",
        a_bound: "Layer",
    },
    Position {
        name: "a trait method's own bounds, with a default body",
        items: "trait Feed: Layer {\n    \
                fn feed<B: Layer<Num = Self::Num>>(&self, b: &B) -> u8 { b.take(self.make()) }\n}\n\n\
                impl Feed for L8 {}",
        use_: "a.feed(&b)",
        a_bound: "Feed",
    },
    Position {
        name: "an impl's method, its trait's bound said at its type",
        items: "trait Feed: Layer {\n    \
                fn feed<B: Layer<Num = Self::Num>>(&self, b: &B) -> u8;\n}\n\n\
                impl Feed for L8 {\n    \
                fn feed<B: Layer<Num = u8>>(&self, b: &B) -> u8 { b.take(self.make()) }\n}",
        use_: "a.feed(&b)",
        a_bound: "Feed",
    },
    Position {
        name: "a nested function's bounds",
        items: "fn outer<A: Layer, B: Layer<Num = A::Num>>(a: &A, b: &B) -> u8 {\n    \
                fn h<C: Layer, D: Layer<Num = C::Num>>(c: &C, d: &D) -> u8 { d.take(c.make()) }\n    \
                h(a, b)\n}",
        use_: "outer(&a, &b)",
        a_bound: "Layer",
    },
    Position {
        name: "an opaque type's bounds",
        items: "fn wrap<A: Layer, B: Layer<Num = A::Num> + Discard>(_a: &A, b: B) \
                -> impl Layer<Num = A::Num> + Discard { b }",
        use_: "wrap(&a, b).take(a.make())",
        a_bound: "Layer",
    },
    Position {
        name: "a closure in a function with the bound",
        items: "fn h<A: Layer, B: Layer<Num = A::Num>>(a: &A, b: &B) -> u8 {\n    \
                let f = |x: A::Num| b.take(x);\n    f(a.make())\n}",
        use_: "h(&a, &b)",
        a_bound: "Layer",
    },
];

/// Who uses it: `main`, or a generic function `mid` that `main` calls,
/// whose bounds say the same, say nothing of `B::Num`, say both are `u8`,
/// or say it through a third parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Caller {
    Main,
    Same,
    Less,
    BothU8,
    Through,
}

const CALLERS: [Caller; 5] = [
    Caller::Main,
    Caller::Same,
    Caller::Less,
    Caller::BothU8,
    Caller::Through,
];

/// The program's own items and `main`, for `position` used by `caller`,
/// with `b` of `ty` made by `make`.
fn program(position: &Position, caller: Caller, make: &str) -> String {
    let a = position.a_bound;
    let mid = match caller {
        Caller::Main => String::new(),
        Caller::Same => format!(
            "fn mid<A: {a} + Discard, B: Layer<Num = A::Num> + Discard>(a: A, b: B) -> u8 {{ {} }}",
            position.use_
        ),
        Caller::Less => format!(
            "fn mid<A: {a} + Discard, B: Layer + Discard>(a: A, b: B) -> u8 {{ {} }}",
            position.use_
        ),
        Caller::BothU8 => format!(
            "fn mid<A: {a}<Num = u8> + Discard, B: Layer<Num = u8> + Discard>(a: A, b: B) -> u8 \
             {{ {} }}",
            position.use_
        ),
        Caller::Through => format!(
            "fn mid<A: {a} + Discard, C: Layer<Num = A::Num>, B: Layer<Num = C::Num> + Discard>(\
             a: A, _c: &C, b: B) -> u8 {{ {} }}",
            position.use_
        ),
    };
    let call = match caller {
        Caller::Main => position.use_.to_string(),
        Caller::Through => "mid(a, &mk_a(), b)".to_string(),
        _ => "mid(a, b)".to_string(),
    };
    format!(
        "{}\n\n{mid}\n\nfn main(os: std::Os) -> Result<(), std::io::Error> {{\n    \
         let mut out = os.stdout;\n    let a = mk_a();\n    {make}\n    let r = {call};\n    \
         out.line(&r)?;\n    Ok(())\n}}\n",
        position.items
    )
}

#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn equalities_between_projections_hold_where_used() {
    let mut failures = Vec::new();
    let mut count = 0;
    for p in &PROVIDERS {
        for position in &POSITIONS {
            for caller in CALLERS {
                for lie in [false, true] {
                    count += 1;
                    let mk = if lie { "mk_lie()" } else { "mk_b()" };
                    let make = p.make.replace("MK", mk);
                    let main = program(position, caller, &make);
                    let got = match p.lib {
                        false => {
                            let shared = format!("{PRELUDE}\n{}", p.items).replace("{x}", "");
                            alone(&format!("{shared}\n{main}"))
                        }
                        true => {
                            let lib = format!("{PRELUDE}\n{}", p.items).replace("{x}", "export ");
                            let uses = "use lib1::{mk_a, mk_b, mk_lie, Layer, L8, L16, L8b};";
                            with_lib(&format!("{uses}\n\n{main}"), &lib)
                        }
                    };
                    // Said of both, `u8` is what each is where it holds; and
                    // a caller that says nothing of `B::Num` can't use it.
                    let holds = !lie && caller != Caller::Less;
                    let ok = match (holds, &got) {
                        (true, Ok(out)) => out == "50\n",
                        (false, Err(m)) => !m.starts_with("accepted"),
                        _ => false,
                    };
                    if !ok {
                        let what = format!(
                            "the bound in {}, `B` = `{}` by {}, used by {caller:?}",
                            position.name,
                            if lie { p.lie_ty } else { p.ty },
                            p.name
                        );
                        failures.push(format!("{what}: {got:?}\n{main}"));
                    }
                }
            }
        }
    }
    assert!(count >= 400, "only {count} programs");
    assert!(
        failures.is_empty(),
        "{} of {count} failed:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// The bounds that go round, each in each place bounds are said: a
/// projection said to be a type with itself in it, two said to be each
/// other, and one said to be what an impl works out to with itself in it,
/// the impl written before the bounds or after. Each is refused, by what
/// it says, and never stops the checker. A struct's or a trait method's
/// bounds are made before any impl is known, so they can't name what one
/// works out to, wherever it's written.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn bounds_that_go_round_are_refused() {
    const ITEMS: &str = r#"trait Tr {
    type X;
}

trait Two {
    type Y;
}

#[derive(Discard where U: Discard)]
struct W<U> { u: U }
"#;
    const IMPL: &str = r#"
impl<U: Tr> Two for W<U> {
    type Y = Option<U::X>;
}
"#;
    // Each set of bounds, of type parameters `A` and `B`, and whether it
    // goes round through `IMPL`, written after the bounds or before.
    let through = "A: Tr<X = <W<A> as Two>::Y>, B";
    let cycles = [
        ("itself", "A: Tr<X = Option<A::X>>, B", "goes round", None),
        (
            "each other",
            "A: Tr<X = B::X>, B: Tr<X = A::X>",
            "go round",
            None,
        ),
        (
            "through an impl before it",
            through,
            "goes round",
            Some(false),
        ),
        (
            "through an impl after it",
            through,
            "goes round",
            Some(true),
        ),
    ];
    let places = [
        ("a function", "fn f<BOUNDS>() {}\n"),
        (
            "a struct",
            "struct S<BOUNDS> { a: Option<A>, b: Option<B> }\n",
        ),
        (
            "an inherent impl",
            "#[derive(Discard)]\nstruct S<P, Q> { p: Option<P>, q: Option<Q> }\n\n\
             impl<BOUNDS> S<A, B> {\n    fn f(&self) {}\n}\n",
        ),
        (
            "a trait impl",
            "trait Go {\n    fn go(&self);\n}\n\n\
             #[derive(Discard)]\nstruct S<P, Q> { p: Option<P>, q: Option<Q> }\n\n\
             impl<BOUNDS> Go for S<A, B> {\n    fn go(&self) {}\n}\n",
        ),
        (
            "a trait's method",
            "trait Go {\n    fn go<BOUNDS>(&self);\n}\n",
        ),
        (
            "a nested function",
            "fn outer() {\n    fn f<BOUNDS>() {}\n}\n",
        ),
    ];
    let mut failures = Vec::new();
    for (cycle, bounds, says, after) in cycles {
        for (place, item) in places {
            let item = item.replace("BOUNDS", bounds);
            let (before, after) = match after {
                None => (IMPL, ""),
                Some(false) => (IMPL, ""),
                Some(true) => ("", IMPL),
            };
            let src = format!("{ITEMS}{before}\n{item}{after}\nfn main() {{}}\n");
            let made_first = matches!(place, "a struct" | "a trait's method");
            let says = match cycle.starts_with("through") && made_first {
                true => "means nothing",
                false => says,
            };
            match alone(&src) {
                Err(m) if m.contains(says) => {}
                got => failures.push(format!("{cycle} in {place}: {got:?}\n{src}")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
