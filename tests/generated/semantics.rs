//! Deterministic program families with known results, paired rejection
//! cases, and declaration permutations. No external fuzz runner is needed.
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone (CI's other platforms are the slowest).

use std::panic::{UnwindSafe, catch_unwind};
use t_lang::error::Phase;

const MAX_BYTES: usize = 4_096;

fn case<T>(label: &str, src: &str, check: impl FnOnce() -> T + UnwindSafe) -> T {
    assert!(src.len() <= MAX_BYTES, "{label}: input exceeds its bound");
    match catch_unwind(check) {
        Ok(value) => value,
        Err(panic) => {
            let why = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("non-string panic");
            panic!("{label}\nsource:\n{src}\n{why}");
        }
    }
}

fn accepted(src: &str, output: &str) {
    let checked = t_lang::check_source(src);
    let program = checked
        .result
        .unwrap_or_else(|e| panic!("{}", e.render_in(&checked.sources)));
    let mut terminal = t_lang::interp::Captured::default();
    let result = t_lang::interp::run(&program.lower(), &mut terminal)
        .unwrap_or_else(|e| panic!("{}", e.render_in(&checked.sources)));
    assert!(matches!(result, t_lang::interp::Value::Variant(_, ref v, _) if v == "Ok"));
    assert_eq!(String::from_utf8(terminal.out).unwrap(), output);
    assert!(terminal.err.is_empty());
}

fn rejected(src: &str, message: &str) {
    let checked = t_lang::check_source(src);
    let error = checked.result.expect_err("accepted an invalid program");
    assert_eq!(error.phase, Phase::Type);
    assert!(
        error.message.contains(message),
        "{}",
        error.render_in(&checked.sources)
    );
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_integer_boundary_guards() {
    // Host i128 arithmetic is an independent oracle for all eight T
    // integer types here, including u64's upper half and signed minima.
    for (ty, min, max) in [
        ("i8", i8::MIN as i128, i8::MAX as i128),
        ("u8", 0, u8::MAX as i128),
        ("i16", i16::MIN as i128, i16::MAX as i128),
        ("u16", 0, u16::MAX as i128),
        ("i32", i32::MIN as i128, i32::MAX as i128),
        ("u32", 0, u32::MAX as i128),
        ("i64", i64::MIN as i128, i64::MAX as i128),
        ("u64", 0, u64::MAX as i128),
    ] {
        for step in [1, 2, 3] {
            for addition in [false, true] {
                let (op, cmp, guard) = if addition {
                    ("+", ">", max - step)
                } else {
                    ("-", "<", min + step)
                };
                for valid in [true, false] {
                    // Weaken the guard by exactly one, admitting the
                    // first value whose arithmetic result is out of range.
                    let bound = guard
                        + if valid {
                            0
                        } else if addition {
                            1
                        } else {
                            -1
                        };
                    let mut src = format!(
                        "fn calc(n: {ty}) -> {ty} with {{}} {{\n\
                         if n {cmp} {bound}{ty} {{ return 0{ty}; }}\n\
                         n {op} {step}{ty}\n}}\n\
                         fn main(os: std::Os) -> Result<(), std::io::Error> {{\n\
                         let mut out = os.stdout;\n"
                    );
                    let mut output = String::new();
                    for n in [min, min + step, max - step, max] {
                        src.push_str(&format!("out.line(&calc({n}{ty}))?;\n"));
                        let value = if addition && n > guard || !addition && n < guard {
                            0
                        } else if addition {
                            n + step
                        } else {
                            n - step
                        };
                        output.push_str(&format!("{value}\n"));
                    }
                    src.push_str("Result::Ok(())\n}\n");
                    case(&format!("{ty}, {op}{step}, valid {valid}"), &src, || {
                        if valid {
                            accepted(&src, &output);
                        } else {
                            rejected(&src, &format!("`{op}` may panic"));
                        }
                    });
                }
            }
        }
    }
}

/// Every permutation of four whole declarations, not their internals.
fn declaration_orders() -> Vec<[usize; 4]> {
    let mut orders = Vec::new();
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                for d in 0..4 {
                    let order = [a, b, c, d];
                    if (0..4).all(|i| !order[..i].contains(&order[i])) {
                        orders.push(order);
                    }
                }
            }
        }
    }
    assert_eq!(orders.len(), 24);
    orders
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_mutation_refinement_and_declaration_orders() {
    // Each route can set the previously positive divisor to zero. A
    // fresh guard must recover the proof; omitting it must be rejected.
    let mutations = [
        "s.divisor = 0;",
        "write(s);",
        "let r: &mut State = s; write(r);",
        "let mut update = || s.divisor = 0; update();",
        "let r: &mut State = s; let mut update = || write(r); update();",
    ];
    for (route, mutation) in mutations.into_iter().enumerate() {
        for guarded in [true, false] {
            let guard = if guarded {
                "if d <= 0 { return 0; }"
            } else {
                ""
            };
            let mut main = String::from(
                "fn main(os: std::Os) -> Result<(), std::io::Error> {\n\
                 let mut out = os.stdout;\n",
            );
            let mut output = String::new();
            for divisor in [-1, 0, 1, 3] {
                for change in [false, true] {
                    main.push_str(&format!(
                        "{{ let mut s = State {{ divisor: {divisor} }};\n\
                         out.line(&compute(&mut s, {change}))?; }}\n"
                    ));
                    let value = if divisor <= 0 || change {
                        0
                    } else {
                        12 / divisor
                    };
                    output.push_str(&format!("{value}\n"));
                }
            }
            main.push_str("Result::Ok(())\n}\n");
            let declarations = [
                "#[derive(Copy, Discard)] struct State { divisor: i64 }".into(),
                // Omit effects on the helper so permutations also exercise
                // inference through a callee declared after its caller.
                "fn write(s: &mut State) { s.divisor = 0; }".into(),
                format!(
                    "fn compute(s: &mut State, change: bool) -> i64 with {{}} {{\n\
                     if s.divisor <= 0 {{ return 0; }}\n\
                     if change {{ {mutation} }}\n\
                     let d = s.divisor;\n{guard}\n\
                     let positive: {{ v: i64 | v > 0 }} = d;\n\
                     12 / positive\n}}"
                ),
                main,
            ];
            for order in declaration_orders() {
                let src = order.map(|i| declarations[i].as_str()).join("\n");
                case(
                    &format!("mutation route {route}, guarded {guarded}, order {order:?}"),
                    &src,
                    || {
                        if guarded {
                            accepted(&src, &output);
                        } else {
                            rejected(&src, "can't prove `v > 0`");
                        }
                    },
                );
            }
        }
    }
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_closure_facts_do_not_escape_early_returns() {
    for initial in [0, -1, 2] {
        for positive in [false, true] {
            let (condition, predicate) = if positive { ("<=", ">") } else { ("==", "!=") };
            for outside_guard in [true, false] {
                let guard = if outside_guard {
                    format!("if d {condition} 0 {{ return 0; }}")
                } else {
                    String::new()
                };
                let src = format!(
                    "fn refined(n: {{ v: i64 | v {predicate} 0 }}) -> i64 {{ n }}\n\
                     fn pick() -> i64 {{ {initial} }}\n\
                     fn compute() -> i64 {{\n\
                     let d = pick();\n\
                     let read = || {{ if d {condition} 0 {{ return 0; }} refined(d) }};\n\
                     let _ = read();\n{guard}\nrefined(d)\n}}\n\
                     fn main(os: std::Os) -> Result<(), std::io::Error> {{\n\
                     let mut out = os.stdout; out.line(&compute())?; Result::Ok(())\n}}"
                );
                case(
                    &format!("initial {initial}, positive {positive}, outer guard {outside_guard}"),
                    &src,
                    || {
                        if outside_guard {
                            let value = if initial == 0 || positive && initial < 0 {
                                0
                            } else {
                                initial
                            };
                            accepted(&src, &format!("{value}\n"));
                        } else {
                            rejected(&src, &format!("can't prove `v {predicate} 0`"));
                        }
                    },
                );
            }
        }
    }
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_borrowed_closure_results_and_early_returns() {
    for initial in [-1, 0, 2] {
        for depth in 0..=2 {
            for inverted in [false, true] {
                for valid in [true, false] {
                    let reference = if valid { "outer" } else { "&local" };
                    let mut body = reference.to_string();
                    for _ in 0..depth {
                        body = format!("{{ let inner = || {body}; inner() }}");
                    }
                    let condition = if inverted { "!stop" } else { "stop" };
                    let src = format!(
                        "fn choose<'a>(outer: &'a i64, stop: bool) -> &'a i64 {{\n\
                         let local: i64 = {initial};\nlet get = || {body};\n\
                         if {condition} {{ return get(); }}\nouter\n}}\n\
                         fn main(os: std::Os) -> Result<(), std::io::Error> {{\n\
                         let mut out = os.stdout; let n = {initial};\n\
                         out.line(&(*choose(&n, true)))?;\n\
                         out.line(&(*choose(&n, false)))?; Result::Ok(())\n}}"
                    );
                    case(
                        &format!(
                            "borrow initial {initial}, depth {depth}, inverted {inverted}, valid {valid}"
                        ),
                        &src,
                        || {
                            if valid {
                                accepted(&src, &format!("{initial}\n{initial}\n"));
                            } else {
                                rejected(&src, "doesn't live long enough");
                            }
                        },
                    );
                }
            }
        }
    }
}

/// Every way the language has of lending a list to code that changes it,
/// one per line: what's known of `l.len()` before must be forgotten after
/// each, whatever its syntax. Step 53 found a call by path,
/// `List::push(&mut l, x)`, that learned what `push` ensures of the list
/// before the call (in every release since 0.43.0); the walk derives its
/// places and lends from the syntax, so each form is a separate way in.
const LEND_FORMS: &[&str] = &[
    "l.push(1u8);",
    "List::push(&mut l, 1u8);",
    "(&mut l).push(1u8);",
    "({ &mut l }).push(1u8);",
    "List::push({ &mut l }, 1u8);",
    "let r: &mut List<u8> = &mut l; List::push(r, 1u8);",
    "(if c { &mut l } else { &mut m }).push(1u8);",
    "grow(&mut l);",
    "grow_w(W { r: &mut l });",
    "match &mut l { r => r.push(1u8) }",
    "(|| l.push(1u8))();",
    "let mut f = || l.push(1u8); f();",
    "let g = |x: &mut List<u8>| x.push(1u8); g(&mut l);",
    "let s = f\"{ { l.push(1u8); 0u8 } }\"; let _ = s;",
    "let mut a = [&mut l]; a[0].push(1u8);",
    "pick(c, &mut l, &mut m).push(1u8);",
    "let r = &mut l; let q = &mut *r; q.push(1u8);",
    "let t = &mut l; let u = t; u.push(1u8);",
    "let mut w = W { r: &mut l }; w.r.push(1u8);",
    "let _ = core::mem::replace(&mut l, List::filled(1, 0u8));",
    "core::mem::swap(&mut l, &mut List::filled(1, 0u8));",
    "let mut o = Some(&mut l); if let Some(r) = &mut o { r.push(1u8); }",
    "for _ in 0..1u8 { l.push(1u8); }",
    "let mut k: u8 = 0; while k < 1 { List::push(&mut l, 1u8); k = k + 1; }",
    "let mut k: u8 = 0; loop { if k > 0 { break; } l.push(1u8); k = k + 1; }",
    "let mut k: u8 = 0; while let Some(_) = Some(k) { if k > 0 { break; } l.push(1u8); k = k + 1; }",
    // Through generic functions, whose free theorems give back the
    // reference given (docs/55-free-theorems.md).
    "Some(&mut l).unwrap().push(1u8);",
    "let r = Some(&mut l).expect(\"l\"); r.push(1u8);",
    "Some(&mut l).unwrap_or(&mut m).push(1u8);",
    "Some(&mut l).ok_or(0u8).unwrap().push(1u8);",
    "let o: Result<&mut List<u8>, u8> = Ok(&mut l); o.ok().unwrap().push(1u8);",
    "pick_t(c, &mut l, &mut m).push(1u8);",
    "id_t(&mut l).push(1u8);",
    "id_t(Some(&mut l)).unwrap().push(1u8);",
];

fn lend_program(change: &str) -> String {
    format!(
        "use alloc::list::List;\n\
         #[derive(Discard)]\n\
         struct W<'a> {{ r: &'a mut List<u8> }}\n\
         fn grow(l: &mut List<u8>) with alloc {{ l.push(1u8); }}\n\
         fn grow_w(w: W) with alloc {{ w.r.push(1u8); }}\n\
         fn pick_t<T: Discard>(c: bool, a: T, b: T) -> T {{ if c {{ a }} else {{ b }} }}\n\
         fn id_t<T>(x: T) -> T {{ x }}\n\
         fn pick<'a>(c: bool, x: &'a mut List<u8>, y: &'a mut List<u8>) -> &'a mut List<u8> {{\n\
         if c {{ x }} else {{ y }}\n}}\n\
         fn read(c: bool) -> u8 with {{alloc, panic}} {{\n\
         let mut l: List<u8> = List::new();\n\
         let mut m: List<u8> = List::new();\n\
         let b: [u8; 1] = [7];\n\
         if l.len() == 0 && m.len() == 0 {{\n{change}\nb[l.len()]\n}} else {{ 0 }}\n}}\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, panic}} {{\n\
         let mut out = os.stdout;\nout.line(&read(true))?;\nOk(())\n}}\n"
    )
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_lend_forms_forget_measures() {
    // Controls: what doesn't touch `l` keeps `l.len() == 0`.
    for keep in ["", "m.push(1u8);", "grow(&mut m);", "let _ = m.len();"] {
        let src = lend_program(keep);
        case(&format!("keep `{keep}`"), &src, || accepted(&src, "7\n"));
    }
    for form in LEND_FORMS {
        // Straight, in one arm of a branch, and in a loop's body.
        for change in [
            form.to_string(),
            format!("if c {{ {form} }}"),
            format!("let mut n: u8 = 0; while n < 1 {{ {form} n = n + 1; }}"),
        ] {
            let src = lend_program(&change);
            case(&format!("lend `{change}`"), &src, || {
                rejected(&src, "can't prove `i < self.len()`")
            });
        }
    }
}

/// What a generic function gives of a type parameter only marker traits
/// bound is one of the values of it it was given (docs/55-free-theorems.md):
/// so each of these is `small(n)`'s value, less than 4, or another that is.
const FREE_FORMS: &[&str] = &[
    "small(n).unwrap()",
    "small(n).expect(\"small\")",
    "Option::unwrap(small(n))",
    "small(n).unwrap_or(3)",
    "sorted(n).unwrap()",
    "sorted(n).expect(\"sorted\")",
    "sorted(n).ok().unwrap()",
    "sorted(n).ok().unwrap_or(1)",
    "small(n).ok_or(0u8).unwrap()",
    "small(n).ok_or(0u8).unwrap_or(3)",
    "id(small(n)).unwrap()",
    "id(small(n).unwrap())",
    "pick(c, small(n).unwrap_or(1), 3)",
    "pick(c, small(n), small(1)).unwrap()",
    "either(small(n), small(1)).unwrap()",
    "{ let o = small(n); let i = o.unwrap(); i }",
    "match Some(small(n).unwrap()) { Some(i) => i, None => 0 }",
    "match left(small(n).unwrap()) { Either::Left(i) => i, Either::Right(_) => 0 }",
    // Not a free theorem, but a closure written in the call: its summary
    // (docs/74-refined-instantiation.md).
    "small(n).map(|x| x).unwrap()",
];

/// The same with `?`, in a function giving back an `Option`.
const FREE_TRY_FORMS: &[&str] = &[
    "small(n)?",
    "id(small(n))?",
    "pick(c, small(n), small(1))?",
    "small(n).ok_or(0u8).ok()?",
    "sorted(n).ok()?",
];

/// And what could be something else: a default, a value a function given
/// as a value or an `Int` makes, or C of a `Plain`, a refinement the
/// argument doesn't have.
const NOT_FREE_FORMS: &[&str] = &[
    "made(small(n).unwrap())",
    "small(n).unwrap_or(4)",
    "plain(n).unwrap()",
    "id(plain(n)).unwrap()",
    "nine(small(n).unwrap())",
    "pick(c, small(n).unwrap_or(1), 4)",
    "pick(c, small(n), plain(1)).unwrap()",
    "either(small(n), plain(1)).unwrap()",
    "small(n).map(same).unwrap()",
    "sorted(n).err().unwrap() as usize",
    "match right(small(n).unwrap()) { Either::Left(i) => i, Either::Right(_) => 9 }",
];

fn free_program(head: &str, body: &str) -> String {
    format!(
        "#[derive(Copy, Discard)]\n\
         enum Either<L, R> {{ Left(L), Right(R) }}\n\
         fn left<T: Copy>(x: T) -> Either<T, bool> {{ Either::Left(x) }}\n\
         fn right<T: Copy>(x: T) -> Either<T, T> {{ Either::Right(x) }}\n\
         fn small(n: usize) -> Option<{{ v: usize | v < 4 }}> {{ if n < 4 {{ Some(n) }} else {{ None }} }}\n\
         fn sorted(n: usize) -> Result<{{ v: usize | v < 4 }}, u8> {{\n\
         if n < 4 {{ Ok(n) }} else {{ Err(0) }}\n}}\n\
         fn plain(n: usize) -> Option<usize> {{ Some(n) }}\n\
         fn pick<T: Copy>(c: bool, a: T, b: T) -> T {{ if c {{ a }} else {{ b }} }}\n\
         fn id<T>(x: T) -> T {{ x }}\n\
         fn same(x: usize) -> usize {{ x }}\n\
         fn either<T: Copy>(a: Option<T>, b: Option<T>) -> Option<T> {{\n\
         match a {{ Some(_) => a, None => b }}\n}}\n\
         fn nine<T: Int>(x: T) -> T {{\nlet _ = x;\n9\n}}\n\
         extern fn zero<T: core::mem::Plain>(dst: &mut T, n: usize);\n\
         fn made<T: core::mem::Plain>(x: T) -> T {{\nlet mut y = x;\n\
         if n_is_two() {{\n// SAFETY: `zero` writes the bytes of the `T` it's lent.\n\
         unsafe {{ zero(&mut y, core::mem::size_of::<T>()) }};\n}}\ny\n}}\n\
         fn n_is_two() -> bool {{ core::mem::size_of::<u8>() == 2 }}\n\
         {head} {{\nlet b: [u8; 4] = [5, 6, 7, 8];\n{body}\n}}\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> with panic {{\n\
         let mut out = os.stdout;\nout.line(&at(true, 2))?;\nOk(())\n}}\n"
    )
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_free_theorem_forms() {
    let head = "#[allow(unused_variables)] fn at(c: bool, n: usize) -> u8 with panic";
    for form in FREE_FORMS {
        let src = free_program(head, &format!("b[{form}]"));
        case(&format!("free `{form}`"), &src, || accepted(&src, "7\n"));
    }
    let head = "#[allow(unused_variables)] fn at_or(c: bool, n: usize) -> Option<u8>";
    for form in FREE_TRY_FORMS {
        let body = format!(
            "Some(b[{form}])\n}}\nfn at(c: bool, n: usize) -> u8 {{\nat_or(c, n).unwrap_or(0)"
        );
        let src = free_program(head, &body);
        case(&format!("free `{form}`"), &src, || accepted(&src, "7\n"));
    }
    let head = "#[allow(unused_variables)] fn at(c: bool, n: usize) -> u8 with panic";
    for form in NOT_FREE_FORMS {
        let src = free_program(head, &format!("b[{form}]"));
        case(&format!("not free `{form}`"), &src, || {
            rejected(&src, "can't prove `i < self.len()`")
        });
    }
}

/// Ways of getting to a field a refinement says is small, each of which
/// must keep what it says (docs/56-field-paths-and-slices.md).
const FIELD_FORMS: &[&str] = &[
    "small(p).x",
    "{ let q = small(p); q.x }",
    "{ let q = small(p); let r = &q; r.x }",
    "pair(p).a.x",
    "pair(p).b.x",
    "{ let q = pair(p); q.b.x }",
    "{ let q = pair(p); let r = &q.a; r.x }",
    "{ let q = small(p); by_ref(&q) }",
    "match Some(small(p)) { Some(q) => q.x, None => 0 }",
    "{ let q = small(p); let Pt { x, .. } = q; x }",
    "{ let mut q = small(p); q.y = 9; q.x }",
    "{ let mut q = small(p); keep(&mut q); q.x }",
];

/// And ways that lose it: a field nothing says is small, or one changed
/// after it was.
const NOT_FIELD_FORMS: &[&str] = &[
    "p.x",
    "pair(p).b.y",
    "{ let q = small(p); by_ref(&p) }",
    "{ let mut q = small(p); q.x = q.y; q.x }",
    "{ let mut q = small(p); bump(&mut q); q.x }",
    "{ let mut q = small(p); q = p; q.x }",
    "match Some(p) { Some(q) => q.x, None => 0 }",
];

fn field_program(form: &str) -> String {
    format!(
        "#[derive(Copy, Discard)]\n\
         struct Pt {{ x: usize, y: usize }}\n\
         #[derive(Copy, Discard)]\n\
         struct Pair {{ a: Pt, b: Pt }}\n\
         fn small(p: Pt) -> {{ q: Pt | q.x < 4 }} {{ if p.x < 4 {{ p }} else {{ Pt {{ x: 0, y: p.y }} }} }}\n\
         fn pair(p: Pt) -> {{ r: Pair | r.a.x < 4 && r.b.x == r.a.x }} {{\n\
         let s = small(p);\nPair {{ a: s, b: s }}\n}}\n\
         fn by_ref(r: &Pt) -> {{ v: usize | v == r.x }} {{ r.x }}\n\
         fn keep(q: &mut Pt) ensures q.x == old(q.x) {{ q.y = 0; }}\n\
         fn bump(q: &mut Pt) {{ q.x = 9; }}\n\
         #[allow(unused_variables, unused_mut)]\n\
         fn at(p: Pt) -> u8 with panic {{\nlet b: [u8; 4] = [5, 6, 7, 8];\nb[{form}]\n}}\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> with panic {{\n\
         let mut out = os.stdout;\nout.line(&at(Pt {{ x: 2, y: 1 }}))?;\nOk(())\n}}\n"
    )
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_field_path_forms() {
    for form in FIELD_FORMS {
        let src = field_program(form);
        case(&format!("field `{form}`"), &src, || accepted(&src, "7\n"));
    }
    for form in NOT_FIELD_FORMS {
        let src = field_program(form);
        case(&format!("not field `{form}`"), &src, || {
            rejected(&src, "can't prove `i < self.len()`")
        });
    }
}

/// Places whose values a type argument refines, each with an expression
/// naming one of them (docs/63-what-is-declared.md).
const REFINED_PLACES: &[&str] = &["arr[0]", "l[0]", "lp[0].1", "tp.1", "g.l[0]", "bx.1"];

/// Ways of getting a `&mut` to such a value: of any place, a borrow of
/// it, kept or not; of the list's and the array's, what their methods and
/// iterators give, through adapters too.
fn refined_refs(place: &str) -> Vec<String> {
    let mut out = vec![
        format!("&mut {place}"),
        format!("{{ let q = &mut {place}; q }}"),
    ];
    if place == "l[0]" {
        for e in [
            "l.get_mut(0).unwrap()",
            "l.iter_mut().next().unwrap()",
            "l.iter_mut().skip(0).next().unwrap()",
            "l.iter_mut().rev().next().unwrap()",
            "l.iter_mut().enumerate().next().unwrap().1",
            "&mut l.as_mut_slice()[0]",
        ] {
            out.push(e.to_string());
        }
    }
    if place == "arr[0]" {
        out.push("arr.iter_mut().next().unwrap()".to_string());
        out.push("&mut arr.as_mut_slice()[0]".to_string());
    }
    out
}

/// Ways of writing through `r`, a `&mut` to a value declared below 5, as
/// pairs: one that keeps that, and one that doesn't, which must be
/// refused, whatever the reference is kept as or given to.
fn refined_writes(r: &str) -> Vec<(String, String)> {
    let both = |f: &dyn Fn(&str) -> String| (f("3"), f("99"));
    vec![
        both(&|v| format!("*{r} = {v};")),
        both(&|v| format!("let q: &mut usize = {r}; *q = {v};")),
        both(&|v| format!("set({r}, {v});")),
        both(&|v| format!("let _ = core::mem::replace({r}, {v});")),
        both(&|v| format!("apply({r}, |q| *q = {v});")),
        // What's swapped in must be declared so, not just be so now: a
        // `&mut` is invariant.
        (
            format!(
                "let mut y: [{{ t: usize | t < 5 }}; 1] = [3]; core::mem::swap({r}, &mut y[0]);"
            ),
            format!("let mut y: [usize; 1] = [3]; core::mem::swap({r}, &mut y[0]);"),
        ),
    ]
}

/// Ways of giving `r` to a function whose type says nothing of what's
/// behind it, which may write anything there: each is refused, whatever
/// it writes.
fn refined_gives(r: &str) -> Vec<String> {
    vec![
        format!("put({r}, 3);"),
        format!("put_o(Some({r}), 3);"),
        format!("put_t(({r}, 0u8), 3);"),
        format!("let f = |q: &mut usize| *q = 3; apply({r}, f);"),
    ]
}

/// A `&mut` to such a value, carried by what says what's behind it only
/// as what's declared there (lemma W8 of docs/63-what-is-declared.md): a
/// call that may have written one of the values it was given there, an
/// `Option`, a tuple, an array's pattern. Until retrospective 23, each but
/// the first said nothing of what's behind it, so 99 could be written.
fn carried_refs(place: &str) -> Vec<String> {
    let given = format!("give(&mut {place}, 2)");
    vec![
        given.clone(),
        format!("Some({given}).unwrap()"),
        format!("{{ let t = ({given}, 0u8); t.0 }}"),
        format!("{{ let [q] = [{given}]; q }}"),
        format!("{{ let [q] = [&mut {place}]; q }}"),
    ]
}

fn refined_write_program(write: &str, place: &str) -> String {
    format!(
        "use alloc::boxed::Box;\n\
         use alloc::list::List;\n\
         #[derive(Discard)]\n\
         struct G {{ l: List<{{ t: usize | t < 5 }}> }}\n\
         fn put(r: &mut usize, v: usize) {{ *r = v }}\n\
         fn put_o(o: Option<&mut usize>, v: usize) {{ if let Some(r) = o {{ *r = v }} }}\n\
         fn put_t(t: (&mut usize, u8), v: usize) {{ *t.0 = v }}\n\
         fn set<T: Discard>(r: &mut T, v: T) {{ *r = v }}\n\
         fn give<'a, T: Discard>(a: &'a mut T, v: T) -> &'a mut T {{ let _ = v; a }}\n\
         fn apply<T, F: FnMut(&mut T) + Discard>(r: &mut T, mut f: F) {{ f(r) }}\n\
         fn main(os: std::Os) -> Result<(), std::io::Error> with {{alloc, panic}} {{\n\
         let mut out = os.stdout;\n\
         let g5: [u8; 5] = [10, 11, 12, 13, 14];\n\
         let mut arr: [{{ t: usize | t < 5 }}; 2] = [1, 2];\n\
         let mut l: List<{{ t: usize | t < 5 }}> = List::new();\n\
         l.push(1);\n\
         let mut lp: List<(u8, {{ t: usize | t < 5 }})> = List::new();\n\
         lp.push((0, 1));\n\
         let mut tp: (u8, {{ t: usize | t < 5 }}) = (0, 1);\n\
         let mut g = G {{ l: List::new() }};\n\
         g.l.push(1);\n\
         let mut bx: Box<(u8, {{ t: usize | t < 5 }})> = Box::new((0, 1));\n\
         if l.len() > 0 && lp.len() > 0 && g.l.len() > 0 {{\n\
         {write}\n\
         out.line(&g5[{place}])?;\n\
         }}\n\
         let _ = (arr, tp);\n\
         Ok(())\n}}\n"
    )
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_writes_through_carried_refs() {
    for place in ["arr[0]", "l[0]", "tp.1", "bx.1"] {
        for r in carried_refs(place) {
            let writes = refined_writes(&r);
            let (good, _) = &writes[0];
            let src = refined_write_program(good, place);
            case(&format!("write `{good}`"), &src, || accepted(&src, "13\n"));
            for (_, bad) in &writes {
                let src = refined_write_program(bad, place);
                case(&format!("write `{bad}`"), &src, || {
                    rejected(&src, "can't prove `t < 5`")
                });
            }
            for give in refined_gives(&r) {
                let src = refined_write_program(&give, place);
                case(&format!("give `{give}`"), &src, || {
                    rejected(&src, "can't prove `t < 5`")
                });
            }
        }
    }
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn generated_writes_through_refined_places() {
    for place in REFINED_PLACES {
        for r in refined_refs(place) {
            for (good, bad) in refined_writes(&r) {
                let src = refined_write_program(&good, place);
                case(&format!("write `{good}`"), &src, || accepted(&src, "13\n"));
                let src = refined_write_program(&bad, place);
                case(&format!("write `{bad}`"), &src, || {
                    rejected(&src, "can't prove `t < 5`")
                });
            }
            for give in refined_gives(&r) {
                let src = refined_write_program(&give, place);
                case(&format!("give `{give}`"), &src, || {
                    rejected(&src, "can't prove `t < 5`")
                });
            }
        }
    }
}
