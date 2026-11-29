//! Deterministic families for `Fn` bounds that leave what calls do open
//! (docs/104-open-fn-bounds.md): a bound in a function, an impl, a trait's
//! method, an opaque result, and another package's exported function;
//! open, `with {}`, `with panic`, `with alloc`, or `with e` of an effect
//! parameter; in a function whose effects are inferred, that says them
//! right, that's exported and says them, or that says none; given a
//! closure that does nothing, may panic, allocates, or both; called from a
//! `main` whose effects are inferred or that says them.
//!
//! A model says which are refused: a bound takes what's within it, and an
//! open one anything; calls of what it bounds do what the bound says, and
//! an open one's or an effect parameter's what the closure does; a function
//! that says its effects must say those; a caller must say what the call
//! does, and no `with` can name an open opaque result's. Each program the
//! model accepts is run by the interpreter, which checks at every
//! allocation that each function being run says `alloc`, with its effect
//! arguments: the closures that allocate do. They're about what programs
//! mean, so they run on Linux alone.

use t_lang::error::Phase;

/// Checks `main` (with `lib` as package `lib1`, if there is one) and, if
/// it's accepted, runs it. Gives the error's message if it's refused, or
/// what went wrong running it.
fn verdict(main: &str, lib: Option<&str>) -> Result<(), String> {
    let read = |p: &std::path::Path| -> std::io::Result<String> {
        match (p.to_str(), lib) {
            (Some("t.toml"), Some(_)) => Ok(
                "libraries = [\"alloc\"]\n\n[dependencies]\nlib1 = { path = \"lib1\" }\n"
                    .to_string(),
            ),
            (Some("lib1/lib.t"), Some(lib)) => Ok(lib.to_string()),
            _ => t_lang::no_files(p),
        }
    };
    let checked = t_lang::check_files(std::path::Path::new("main.t"), main, &read);
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(
                e.phase,
                Phase::Type,
                "{}\n{main}\n{}",
                lib.unwrap_or(""),
                e.render_in(&checked.sources)
            );
            return Err(e.message);
        }
    };
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut terminal = t_lang::interp::Captured::default();
        t_lang::interp::run(&program.lower(), &mut terminal)
    }));
    match run {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(format!(
            "accepted, but it failed: {}",
            e.render_in(&checked.sources)
        )),
        Err(_) => Err("accepted, but the interpreter found an effect not said".to_string()),
    }
}

/// A set of effects, of `alloc` and `panic`.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Fx {
    alloc: bool,
    panic: bool,
}

impl Fx {
    const NONE: Fx = Fx {
        alloc: false,
        panic: false,
    };

    fn within(self, other: Fx) -> bool {
        (!self.alloc || other.alloc) && (!self.panic || other.panic)
    }

    /// As a `with` says it.
    fn text(self) -> &'static str {
        match (self.alloc, self.panic) {
            (false, false) => "{}",
            (true, false) => "alloc",
            (false, true) => "panic",
            (true, true) => "{alloc, panic}",
        }
    }
}

/// What a bound says of its calls.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bound {
    /// No `with`: open, `F::e`.
    Open,
    /// `with X`.
    At(Fx),
    /// `with e`, of an effect parameter `e`.
    Param,
}

const BOUNDS: [Bound; 5] = [
    Bound::Open,
    Bound::At(Fx::NONE),
    Bound::At(Fx {
        alloc: false,
        panic: true,
    }),
    Bound::At(Fx {
        alloc: true,
        panic: false,
    }),
    Bound::Param,
];

impl Bound {
    /// What's after the signature in the bound.
    fn with(self) -> String {
        match self {
            Bound::Open => String::new(),
            Bound::At(x) => format!(" with {}", x.text()),
            Bound::Param => " with e".to_string(),
        }
    }

    /// The effect parameter it needs declared, if it does.
    fn param(self) -> &'static str {
        match self {
            Bound::Param => "effect e, ",
            _ => "",
        }
    }

    /// What a `with` says its calls do in, with the bound on `ty`.
    fn calls(self, ty: &str) -> String {
        match self {
            Bound::Open => format!("{ty}::e"),
            Bound::At(x) => x.text().to_string(),
            Bound::Param => "e".to_string(),
        }
    }

    /// What a `with` that says its calls do and may also panic says, with
    /// the bound on `ty`.
    fn calls_and_panic(self, ty: &str) -> String {
        match self {
            Bound::At(x) => Fx { panic: true, ..x }.text().to_string(),
            b => format!("{{panic, {}}}", b.calls(ty)),
        }
    }

    /// Does it take a closure that does `a`?
    fn takes(self, a: Fx) -> bool {
        match self {
            Bound::Open | Bound::Param => true,
            Bound::At(x) => a.within(x),
        }
    }

    /// What a call of what it bounds does, given a closure that does `a`,
    /// as a caller sees it.
    fn does(self, a: Fx) -> Fx {
        match self {
            Bound::Open | Bound::Param => a,
            Bound::At(x) => x,
        }
    }

    /// Does a body whose calls of what it bounds are all it does do nothing,
    /// as its function sees it?
    fn inside_none(self) -> bool {
        self == Bound::At(Fx::NONE)
    }
}

/// How the function with the bound says its effects.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Own {
    /// It doesn't, and isn't exported: inferred.
    Inferred,
    /// It says what its calls do.
    Says,
    /// It's exported, and says what its calls do.
    Exported,
    /// It says `with {}`.
    Wrong,
}

/// A closure given to the bound, and what it does.
struct Arg {
    text: &'static str,
    does: Fx,
}

const ARGS: [Arg; 4] = [
    Arg {
        text: "|| 7u8",
        does: Fx::NONE,
    },
    Arg {
        text: "|| opaque() + 250",
        does: Fx {
            alloc: false,
            panic: true,
        },
    },
    Arg {
        text: "|| {\n        let b = Box::new(3u8);\n        *b\n    }",
        does: Fx {
            alloc: true,
            panic: false,
        },
    },
    Arg {
        text: "|| {\n        let b = Box::new(opaque());\n        *b + 250\n    }",
        does: Fx {
            alloc: true,
            panic: true,
        },
    },
];

/// What `main` says it does, if it says.
const CALLERS: [Option<Fx>; 5] = [
    None,
    Some(Fx::NONE),
    Some(Fx {
        alloc: false,
        panic: true,
    }),
    Some(Fx {
        alloc: true,
        panic: false,
    }),
    Some(Fx {
        alloc: true,
        panic: true,
    }),
];

const PRELUDE: &str = "use alloc::boxed::Box;

fn opaque() -> u8 { 1 }
";

/// `main`'s `with`, or none.
fn says(c: Option<Fx>) -> String {
    c.map_or(String::new(), |c| format!(" with {}", c.text()))
}

/// What `own` makes the function with the bound say, with the bound on
/// `ty`.
fn own_with(own: Own, b: Bound, ty: &str) -> String {
    match own {
        Own::Inferred => String::new(),
        Own::Says | Own::Exported => format!(" with {}", b.calls(ty)),
        Own::Wrong => " with {}".to_string(),
    }
}

/// Whether the model accepts a program whose function with bound `b` says
/// its effects as `own`, given a closure that does `a`, called by a `main`
/// that says `c`.
fn accepts(b: Bound, own: Own, a: Fx, c: Option<Fx>) -> bool {
    if !b.takes(a) {
        return false;
    }
    if own == Own::Wrong && !b.inside_none() {
        return false;
    }
    let call = match own {
        Own::Wrong => Fx::NONE,
        _ => b.does(a),
    };
    c.is_none_or(|c| call.within(c))
}

/// Runs each case, and fails with every one the model and the checker or
/// the interpreter disagree on.
fn run_all(cases: Vec<(String, Option<String>, bool)>) {
    let mut wrong = Vec::new();
    let n = cases.len();
    for (main, lib, accept) in cases {
        let got = verdict(&main, lib.as_deref());
        let ok = match (&got, accept) {
            (Ok(()), true) => true,
            (Err(e), false) => !e.starts_with("accepted"),
            _ => false,
        };
        if !ok {
            wrong.push(format!(
                "{}{main}\nexpected {}, got {got:?}\n",
                lib.map(|l| format!("{l}\n// main.t:\n"))
                    .unwrap_or_default(),
                if accept { "it to run" } else { "an error" },
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {n} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The bound on a function's own type parameter.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn in_a_function() {
    let mut cases = Vec::new();
    for b in BOUNDS {
        for own in [Own::Inferred, Own::Says, Own::Exported, Own::Wrong] {
            for a in &ARGS {
                for c in CALLERS {
                    let vis = if own == Own::Exported { "export " } else { "" };
                    let main = format!(
                        "{PRELUDE}\n{vis}fn h<{}F: Fn() -> u8{} + Discard>(f: F) -> u8{} {{ f() }}\n\n\
                         fn main(){} {{\n    let _v = h({});\n}}\n",
                        b.param(),
                        b.with(),
                        own_with(own, b, "F"),
                        says(c),
                        a.text
                    );
                    cases.push((main, None, accepts(b, own, a.does, c)));
                }
            }
        }
    }
    run_all(cases);
}

/// The bound on an impl's type parameter, of its own method.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn in_an_impl() {
    let mut cases = Vec::new();
    for b in BOUNDS {
        for own in [Own::Inferred, Own::Says, Own::Wrong] {
            for a in &ARGS {
                for c in CALLERS {
                    let main = format!(
                        "{PRELUDE}\n#[derive(Discard where F: Discard)]\nstruct S<F> {{ f: F }}\n\n\
                         impl<{}F: Fn() -> u8{}> S<F> {{\n    fn get(&self) -> u8{} {{ (self.f)() }}\n}}\n\n\
                         fn main(){} {{\n    let s = S {{ f: {} }};\n    let _v = s.get();\n}}\n",
                        b.param(),
                        b.with(),
                        own_with(own, b, "F"),
                        says(c),
                        a.text
                    );
                    // An impl's effect parameter must be in its type: one
                    // an `Fn` bound would decide is refused (lemma O6).
                    let accept = b != Bound::Param && accepts(b, own, a.does, c);
                    cases.push((main, None, accept));
                }
            }
        }
    }
    run_all(cases);
}

/// The bound on a trait's method's type parameter, kept by its impl, called
/// on the impl's type and through a type parameter.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn in_a_trait_method() {
    let mut cases = Vec::new();
    for b in BOUNDS {
        for own in [Own::Says, Own::Wrong] {
            for a in &ARGS {
                for c in CALLERS {
                    for generic in [false, true] {
                        let call = match generic {
                            false => format!("    let _v = U {{}}.call({});\n", a.text),
                            true => "    let _v = go(&U {});\n".to_string(),
                        };
                        let go = match generic {
                            false => String::new(),
                            true => {
                                format!("fn go<T: Run>(t: &T) -> u8 {{ t.call({}) }}\n\n", a.text)
                            }
                        };
                        let main = format!(
                            "{PRELUDE}\ntrait Run {{\n    fn call<{p}F: FnMut() -> u8{w} + Discard>(&self, f: F) -> u8{};\n}}\n\n\
                             #[derive(Discard)]\nstruct U {{}}\n\n\
                             impl Run for U {{\n    fn call<{p}G: FnMut() -> u8{w} + Discard>(&self, mut g: G) -> u8{} {{ g() }}\n}}\n\n\
                             {go}fn main(){} {{\n{call}}}\n",
                            own_with(own, b, "F"),
                            own_with(own, b, "G"),
                            says(c),
                            p = b.param(),
                            w = b.with(),
                        );
                        cases.push((main, None, accepts(b, own, a.does, c)));
                    }
                }
            }
        }
    }
    run_all(cases);
}

/// The bound of an opaque result, which no caller's `with` can name if
/// it's open.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn in_an_opaque_result() {
    let mut cases = Vec::new();
    for b in &BOUNDS[..4] {
        for a in &ARGS {
            for c in CALLERS {
                let main = format!(
                    "{PRELUDE}\nfn mk() -> impl Fn() -> u8{} + Discard {{ {} }}\n\n\
                     fn main(){} {{\n    let f = mk();\n    let _v = f();\n}}\n",
                    b.with(),
                    a.text,
                    says(c)
                );
                let accept = b.takes(a.does)
                    && match (b, c) {
                        (_, None) => true,
                        (Bound::Open, Some(_)) => false,
                        (b, Some(c)) => b.does(a.does).within(c),
                    };
                cases.push((main, None, accept));
            }
        }
    }
    run_all(cases);
}

/// The bound of another package's exported function, which says its
/// effects (docs/24-visibility.md, E4).
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn in_another_package() {
    let mut cases = Vec::new();
    for b in BOUNDS {
        for own in [Own::Exported, Own::Wrong] {
            let lib = format!(
                "export fn h<{}F: Fn() -> u8{} + Discard>(f: F) -> u8{} {{ f() }}\n",
                b.param(),
                b.with(),
                own_with(own, b, "F")
            );
            for a in &ARGS {
                for c in CALLERS {
                    let main = format!(
                        "{PRELUDE}\nfn main(){} {{\n    let _v = lib1::h({});\n}}\n",
                        says(c),
                        a.text
                    );
                    cases.push((main, Some(lib.clone()), accepts(b, own, a.does, c)));
                }
            }
        }
    }
    run_all(cases);
}

/// What an impl's method inherits of its trait's (the inheritance family of
/// retrospective 15): the trait's bound and the impl's, each of every kind,
/// the impl's type parameter named apart and its closure `mut`, saying all
/// the trait's method says or less; called on the impl's type and through a
/// type parameter. Only an impl whose bound is the trait's is accepted
/// (lemma O5 of docs/104-open-fn-bounds.md).
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn inherited_by_an_impl() {
    let mut cases = Vec::new();
    for want in BOUNDS {
        for got in BOUNDS {
            for less in [false, true] {
                for a in &ARGS {
                    for generic in [false, true] {
                        // The trait's says it may also panic; the impl's
                        // says that too, or only what its calls do.
                        let trait_with = format!(" with {}", want.calls_and_panic("F"));
                        let impl_with = match less {
                            false => format!(" with {}", got.calls_and_panic("G")),
                            true => format!(" with {}", got.calls("G")),
                        };
                        let (call, go) = match generic {
                            false => (
                                format!("    let _v = U {{}}.call({});\n", a.text),
                                String::new(),
                            ),
                            true => (
                                "    let _v = go(&U {});\n".to_string(),
                                format!("fn go<T: Run>(t: &T) -> u8 {{ t.call({}) }}\n\n", a.text),
                            ),
                        };
                        let main = format!(
                            "{PRELUDE}\ntrait Run {{\n    fn call<{}F: FnMut() -> u8{} + Discard>(&self, f: F) -> u8{trait_with};\n}}\n\n\
                             #[derive(Discard)]\nstruct U {{}}\n\n\
                             impl Run for U {{\n    fn call<{}G: FnMut() -> u8{} + Discard>(&self, mut g: G) -> u8{impl_with} {{ g() }}\n}}\n\n\
                             {go}fn main() {{\n{call}}}\n",
                            want.param(),
                            want.with(),
                            got.param(),
                            got.with(),
                        );
                        cases.push((main, None, want == got && want.takes(a.does)));
                    }
                }
            }
        }
    }
    run_all(cases);
}

/// What decides an open bound's `F::e`: the caller's view of what it gives,
/// here a type parameter `G` known only by its bound `with X`, and never
/// what the copy's `F` turns out to do. `inner` takes a function pointer of
/// type `fn() -> u8 with F::e`, which `outer` gives one within `X`; the
/// copy of `inner` for each closure must still know it does `X` (lemma O2
/// of docs/104-open-fn-bounds.md).
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn decided_where_called() {
    // A function for the pointer, and what it does.
    let ptrs: [(&str, Fx); 3] = [
        ("fn ptr() -> u8 { 3 }\n", Fx::NONE),
        (
            "fn ptr() -> u8 { opaque() + 250 }\n",
            Fx {
                alloc: false,
                panic: true,
            },
        ),
        (
            "fn ptr() -> u8 {\n    let b = Box::new(3u8);\n    *b\n}\n",
            Fx {
                alloc: true,
                panic: false,
            },
        ),
    ];
    let mut cases = Vec::new();
    for (ptr, p) in ptrs {
        for x in CALLERS.iter().flatten() {
            for a in &ARGS {
                for c in CALLERS {
                    let main = format!(
                        "{PRELUDE}\n{ptr}\nfn inner<F: Fn() -> u8 + Discard>(_f: F, h: fn() -> u8 with F::e) -> u8 {{ h() }}\n\n\
                         fn outer<G: Fn() -> u8 with {x} + Discard>(g: G) -> u8 with {x} {{ inner(g, ptr) }}\n\n\
                         fn main(){} {{\n    let _v = outer({});\n}}\n",
                        says(c),
                        a.text,
                        x = x.text(),
                    );
                    let accept = p.within(*x) && a.does.within(*x) && c.is_none_or(|c| x.within(c));
                    cases.push((main, None, accept));
                }
            }
        }
    }
    run_all(cases);
}

/// The same, with `inner` saying its effects, `with F::e` or `with <F as
/// FnOnce>::e`, under an open bound or one that says `with Y`: what it says
/// is what the bound says, in every copy, as monomorphisation must take it
/// too (until 0.112.1 it worked a written `F::e` out again at the copy's
/// closure; retrospective 21).
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn decided_where_called_said() {
    let ptrs: [(&str, Fx); 3] = [
        ("fn ptr() -> u8 { 3 }\n", Fx::NONE),
        (
            "fn ptr() -> u8 { opaque() + 250 }\n",
            Fx {
                alloc: false,
                panic: true,
            },
        ),
        (
            "fn ptr() -> u8 {\n    let b = Box::new(3u8);\n    *b\n}\n",
            Fx {
                alloc: true,
                panic: false,
            },
        ),
    ];
    let bounds = [
        Bound::Open,
        Bound::At(Fx::NONE),
        Bound::At(Fx {
            alloc: true,
            panic: false,
        }),
        Bound::At(Fx {
            alloc: false,
            panic: true,
        }),
    ];
    let owns = ["", " with F::e", " with <F as FnOnce>::e"];
    let mut cases = Vec::new();
    for (ptr, p) in ptrs {
        for b in bounds {
            for own in owns {
                for x in CALLERS.iter().flatten() {
                    for a in &ARGS {
                        for c in [None, CALLERS[4]] {
                            let main = format!(
                                "{PRELUDE}\n{ptr}\nfn inner<F: Fn() -> u8{} + Discard>(_f: F, h: fn() -> u8 with F::e) -> u8{own} {{ h() }}\n\n\
                                 fn outer<G: Fn() -> u8 with {x} + Discard>(g: G) -> u8 with {x} {{ inner(g, ptr) }}\n\n\
                                 fn main(){} {{\n    let _v = outer({});\n}}\n",
                                b.with(),
                                says(c),
                                a.text,
                                x = x.text(),
                            );
                            // What `inner`'s `F::e` is: decided by `outer`,
                            // as `X`, or what its bound says.
                            let fe = match b {
                                Bound::At(y) => y,
                                _ => *x,
                            };
                            let accept = b.takes(*x)
                                && p.within(fe)
                                && fe.within(*x)
                                && a.does.within(*x)
                                && c.is_none_or(|c| x.within(c));
                            cases.push((main, None, accept));
                        }
                    }
                }
            }
        }
    }
    run_all(cases);
}

/// What an impl's open bound's calls are where the impl is used, through
/// an inherent method, a trait's method called on the type, and an
/// associated effect, `T::e`: of a closure, what it does; of a type
/// parameter `G`, what calls of `G` do, `<G as FnOnce>::e`, which `G`'s
/// own bound says only the most of. An impl is copied for each type, not
/// for each use: so a function that does more than calls of `G` may do
/// can't be given where calls of `G` are what it's typed by, though `G`'s
/// bound allows that much (lemma O6 of docs/104-open-fn-bounds.md; until
/// 0.112.1 the impl's effect parameter was decided by `G`'s bound, and the
/// copy for the closure `G` stood for did less: retrospective 21). An
/// impl whose bound says `with Y` has `Y`, as everywhere. In the program's
/// package, and in another's.
#[test]
#[cfg_attr(not(target_os = "linux"), ignore)]
fn impl_decided_where_used() {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Inherent,
        Method,
        Assoc,
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Site {
        Generic(Bound),
        Concrete,
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Pass {
        // A function that does this.
        Ptr(Fx),
        // `outer`'s own `h: fn() -> u8 with G::e`, given one that does this.
        Through(Fx),
    }
    let alloc = Fx {
        alloc: true,
        panic: false,
    };
    let ptr = |fx: Fx| if fx.alloc { "allocs" } else { "none" };
    let args = [&ARGS[0], &ARGS[2]];
    let mut cases = Vec::new();
    for kind in [Kind::Inherent, Kind::Method, Kind::Assoc] {
        for ib in [Bound::Open, Bound::At(alloc)] {
            let lib = format!(
                "use alloc::boxed::Box;\n\n\
                 #[derive(Discard where F: Discard)]\nexport struct S<F> {{ f: F }}\n\n\
                 impl<F> S<F> {{\n    export fn new(f: F) -> S<F> {{ S {{ f }} }}\n}}\n\n{}",
                match kind {
                    Kind::Inherent => format!(
                        "impl<F: Fn() -> u8{} + Discard> S<F> {{\n    export fn conv(&self, h: fn() -> u8 with F::e) -> u8 with F::e {{ h() }}\n}}\n",
                        ib.with()
                    ),
                    Kind::Method | Kind::Assoc => format!(
                        "export trait Go {{\n    effect e;\n    fn go(&self, h: fn() -> u8 with Self::e) -> u8 with Self::e;\n}}\n\n\
                         impl<F: Fn() -> u8{} + Discard> Go for S<F> {{\n    effect e = F::e;\n    fn go(&self, h: fn() -> u8 with F::e) -> u8 with F::e {{ h() }}\n}}\n\n\
                         export fn run<T: Go>(t: &T, h: fn() -> u8 with T::e) -> u8 with T::e {{ t.go(h) }}\n",
                        ib.with()
                    ),
                }
            );
            let sites = [
                Site::Generic(Bound::At(alloc)),
                Site::Generic(Bound::At(Fx::NONE)),
                Site::Generic(Bound::Open),
                Site::Concrete,
            ];
            for site in sites {
                let passes: Vec<Pass> = match site {
                    Site::Generic(_) => vec![
                        Pass::Ptr(Fx::NONE),
                        Pass::Ptr(alloc),
                        Pass::Through(Fx::NONE),
                        Pass::Through(alloc),
                    ],
                    Site::Concrete => vec![Pass::Ptr(Fx::NONE), Pass::Ptr(alloc)],
                };
                for pass in passes {
                    for a in args {
                        for other in [false, true] {
                            let at = if other { "lib1::" } else { "" };
                            let h = match pass {
                                Pass::Ptr(fx) => ptr(fx),
                                Pass::Through(_) => "h",
                            };
                            let call = match kind {
                                Kind::Inherent => format!("s.conv({h})"),
                                Kind::Method => format!("s.go({h})"),
                                Kind::Assoc => format!("{at}run(&s, {h})"),
                            };
                            let body = match site {
                                Site::Generic(gb) => {
                                    let (hp, given) = match pass {
                                        Pass::Through(fx) => {
                                            (", h: fn() -> u8 with G::e", format!(", {}", ptr(fx)))
                                        }
                                        Pass::Ptr(_) => ("", String::new()),
                                    };
                                    format!(
                                        "fn outer<G: Fn() -> u8{} + Discard>(g: G{hp}) -> u8 {{\n    let s = {at}S::new(g);\n    {call}\n}}\n\n\
                                         fn main() {{\n    let _v = outer({}{given});\n}}\n",
                                        gb.with(),
                                        a.text
                                    )
                                }
                                Site::Concrete => format!(
                                    "fn main() {{\n    let s = {at}S::new({});\n    let _v = {call};\n}}\n",
                                    a.text
                                ),
                            };
                            let fns = "fn none() -> u8 { 3 }\n\nfn allocs() -> u8 {\n    let b = Box::new(3u8);\n    *b\n}\n";
                            let uses = match (other, kind) {
                                (true, Kind::Inherent) => "",
                                (true, _) => "use lib1::Go;\n",
                                (false, _) => "",
                            };
                            let main = match other {
                                true => format!("{uses}use alloc::boxed::Box;\n\n{fns}\n{body}"),
                                false => format!("{lib}\n{fns}\n{body}"),
                            };
                            // What the function given must be within, and
                            // whether the impl's bound holds at all.
                            enum Room {
                                At(Fx),
                                Rigid,
                            }
                            let (room, holds) = match (ib, site) {
                                (Bound::At(y), Site::Generic(Bound::At(x))) => {
                                    (Room::At(y), x.within(y))
                                }
                                (Bound::At(_), Site::Generic(_)) => (Room::Rigid, false),
                                (Bound::At(y), Site::Concrete) => (Room::At(y), a.does.within(y)),
                                (_, Site::Generic(_)) => (Room::Rigid, true),
                                // A closure's effects are inferred, at
                                // least what it does: as much as is needed.
                                (_, Site::Concrete) => (
                                    Room::At(Fx {
                                        alloc: true,
                                        panic: true,
                                    }),
                                    true,
                                ),
                            };
                            // What's given does at most this, by its type.
                            let given = match (pass, site) {
                                (Pass::Ptr(fx), _) => Some(fx),
                                (Pass::Through(_), Site::Generic(Bound::At(x))) => Some(x),
                                // `G::e`, a parameter of `outer`'s.
                                (Pass::Through(_), _) => None,
                            };
                            let fits = match (room, given) {
                                (Room::At(y), Some(g)) => g.within(y),
                                (Room::Rigid, Some(g)) => g == Fx::NONE,
                                (Room::At(_), None) => false,
                                (Room::Rigid, None) => false,
                            };
                            // `outer`'s own bound takes what `main` gives.
                            let outer_takes = match (site, pass) {
                                (Site::Generic(gb), Pass::Through(fx)) => {
                                    gb.takes(a.does) && gb.takes(fx)
                                }
                                (Site::Generic(gb), _) => gb.takes(a.does),
                                (Site::Concrete, _) => true,
                            };
                            let lib = other.then(|| lib.clone());
                            cases.push((main, lib, holds && fits && outer_takes));
                        }
                    }
                }
            }
        }
    }
    run_all(cases);
}
