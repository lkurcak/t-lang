//! A place lent straight to a call-scoped `&mut X`, `X` a type parameter
//! of the callee (docs/109-what-a-lend-keeps.md): its own refinement is
//! proved again after the call, not asked of every value the callee may
//! leave there. A family of callees with another way to a value of `X`
//! (a bound that makes one, `Plain`, which C may write, another argument
//! by value, behind a second
//! `&mut`, in an `Option`, in a `Cell`, a closure given the `&mut`, a
//! result) × a body that keeps the refinement or breaks it × the place
//! lent (a refined local, a field refined alone, a field refined with
//! another, what a refined `&mut` points to), each with a value that
//! breaks the refinement where the callee can get one. Every program is
//! refused or runs with the interpreter's oracle quiet; the honest ones
//! that say why they keep it are accepted.
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use std::panic::catch_unwind;

enum Verdict {
    Refused(String),
    Ran,
    Broke(String),
}

fn verdict(src: &str) -> Verdict {
    let checked = t_lang::check_source(src);
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => return Verdict::Refused(e.render_in(&checked.sources)),
    };
    let lowered = program.lower();
    let run = catch_unwind(|| {
        let mut terminal = t_lang::interp::Captured::default();
        let _ = t_lang::interp::run(&lowered, &mut terminal);
    });
    match run {
        Ok(()) => Verdict::Ran,
        Err(panic) => {
            let why = (panic.downcast_ref::<String>().cloned())
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Verdict::Broke(why)
        }
    }
}

/// A callee: `(label, bounds and type parameters after `X: Discard`,
/// parameters after `x: &mut X`, its result, its body, what the caller
/// declares first, the arguments after the place, whether it keeps the
/// refinement and says why, so must be accepted)`. The caller's values
/// break the refinement, `v > 0` (or `v >= k`, `k` 1), where `honest` is
/// false.
type Callee = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
);

const CALLEES: &[Callee] = &[
    ("noop", "", "", "", "let _ = x;", "", "", true),
    ("maker", " + Mk", "", "", "*x = X::mk();", "", "", false),
    // A bound that can make one, and a postcondition that says it's left
    // as it was: refused before step 109, as the bound could make what
    // the call may leave there anything.
    (
        "maker_kept",
        " + Mk",
        "",
        " ensures *x == old(*x)",
        "let _ = x;",
        "",
        "",
        true,
    ),
    (
        "int_kept",
        " + core::num::Int",
        "",
        " ensures *x == old(*x)",
        "let _ = x;",
        "",
        "",
        true,
    ),
    (
        "int",
        " + core::num::Int",
        "",
        "",
        "*x = core::num::least::<X>();",
        "",
        "",
        false,
    ),
    // C may write any bytes in a `Plain` place (docs/113-plain.md).
    (
        "plain",
        " + core::mem::Plain",
        "",
        "",
        "// SAFETY: `zero` writes the bytes of the `X` it's lent.
    unsafe { zero(x, core::mem::size_of::<X>()) };",
        "",
        "",
        false,
    ),
    (
        "plain_kept",
        " + core::mem::Plain",
        "",
        " ensures *x == old(*x)",
        "let _ = x;",
        "",
        "",
        true,
    ),
    ("value", "", ", y: X", "", "*x = y;", "", ", 0", false),
    ("value_ok", "", ", y: X", "", "*x = y;", "", ", 5", true),
    (
        "second",
        "",
        ", y: &mut X",
        "",
        "core::mem::swap(x, y);",
        "let mut z: u32 = 0;",
        ", &mut z",
        false,
    ),
    (
        "option",
        "",
        ", o: Option<X>",
        "",
        "if let Some(v) = o { *x = v; }",
        "",
        ", Some(0)",
        false,
    ),
    (
        "cell",
        " + Copy",
        ", c: &core::cell::Cell<X>",
        "",
        "*x = c.get();",
        "let c = core::cell::Cell::new(0u32);",
        ", &c",
        false,
    ),
    (
        "closure",
        ", F: FnOnce(&mut X)",
        ", f: F",
        "",
        "f(x);",
        "",
        ", |r: &mut u32| *r = 0",
        false,
    ),
    (
        "closure_ok",
        ", F: FnOnce(&mut X)",
        ", f: F",
        "",
        "f(x);",
        "",
        ", |r: &mut u32| *r = 7",
        true,
    ),
    (
        "result",
        " + Mk",
        "",
        " -> X",
        "core::mem::replace(x, X::mk())",
        "",
        "",
        false,
    ),
    (
        "consumer",
        " + See",
        "",
        "",
        "let _ = x.see();",
        "",
        "",
        true,
    ),
];

/// Where the place lent is: `(label, declarations, the caller's body with
/// `@CALL@` for the call of `CALL(place ..)`)`.
const PLACES: &[(&str, &str, &str)] = &[
    (
        "local",
        "",
        "let mut a: { v: u32 | v > 0 } = 1;
    @PRE@
    let _ = @CALL@(&mut a@ARGS@);
    let b: { v: u32 | v > 0 } = a;
    let _ = b;",
    ),
    (
        "field",
        "#[derive(Copy, Discard)]
struct S { f: { v: u32 | v > 0 } }",
        "let mut s = S { f: 1 };
    @PRE@
    let _ = @CALL@(&mut s.f@ARGS@);
    let b: { v: u32 | v > 0 } = s.f;
    let _ = b;",
    ),
    (
        "sibling",
        "#[derive(Copy, Discard)]
struct S { k: u32, f: { v: u32 | v >= k } }",
        "let mut s = S { k: 1, f: 1 };
    @PRE@
    let _ = @CALL@(&mut s.f@ARGS@);
    let b: { v: u32 | v >= 1 } = s.f;
    let _ = b;",
    ),
    (
        "deref",
        "fn via(r: &mut { v: u32 | v > 0 }) {
    @PRE@
    let _ = @CALL@(r@ARGS@);
    let b: { v: u32 | v > 0 } = *r;
    let _ = b;
}",
        "let mut a: { v: u32 | v > 0 } = 1;
    via(&mut a);
    let b: { v: u32 | v > 0 } = a;
    let _ = b;",
    ),
];

fn program(callee: &Callee, place: &(&str, &str, &str)) -> String {
    let &(_, bounds, params, ret, body, pre, args, _) = callee;
    let &(label, decls, caller) = place;
    // What's declared before the call is in `via`, where the call is, for
    // `deref`.
    let (decls, caller) = match label {
        "deref" => (decls.replace("@PRE@", pre), caller.to_string()),
        _ => (decls.to_string(), caller.replace("@PRE@", pre)),
    };
    let text = format!(
        "extern fn zero<T: core::mem::Plain>(dst: &mut T, n: usize);

trait Mk {{
    fn mk() -> Self;
}}

impl Mk for u32 {{
    fn mk() -> u32 {{ 0 }}
}}

trait See {{
    fn see(&self) -> u8;
}}

impl See for u32 {{
    fn see(&self) -> u8 {{ 1 }}
}}

fn go<X: Discard{bounds}>(x: &mut X{params}){ret} {{
    {body}
}}

{decls}

fn main() {{
    {caller}
}}
"
    );
    text.replace("@CALL@", "go").replace("@ARGS@", args)
}

fn all() -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    for c in CALLEES {
        for p in PLACES {
            out.push((format!("{} at {}", c.0, p.0), c.7, program(c, p)));
        }
    }
    out
}

#[test]
#[cfg_attr(
    not(target_os = "linux"),
    ignore = "the same on every platform: run on Linux"
)]
fn lent_whole_is_proved_again_after() {
    // To look at them: `T_DUMP_LENT=dir cargo test --test generated_rest
    // lent_whole`.
    if let Ok(dir) = std::env::var("T_DUMP_LENT") {
        for (label, _, src) in all() {
            std::fs::write(format!("{dir}/{}.t", label.replace(' ', "_")), &src).unwrap();
        }
    }
    let mut off = Vec::new();
    let mut refused = 0;
    for (label, honest, src) in all() {
        match verdict(&src) {
            Verdict::Ran => {}
            Verdict::Broke(why) => off.push(format!("{label}: broke: {why}\n{src}")),
            Verdict::Refused(e) if honest => {
                off.push(format!("{label}: refused, though it keeps it: {e}\n{src}"))
            }
            Verdict::Refused(_) => refused += 1,
        }
    }
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    // Every callee that can break it, at every place, is refused.
    let breaking = CALLEES.iter().filter(|c| !c.7).count() * PLACES.len();
    assert_eq!(refused, breaking);
}
