//! A generated family of `match`es on slices, `[a, .., z]` and
//! `[first, rest @ ..]` (docs/143-slice-patterns.md), beside a model of
//! them here: of slices of `bool`s, integers, options, tuples and slices,
//! as they are, behind another reference, in an option, a tuple and a
//! struct, with alternatives and guards, drawn at random of seeds.
//!
//! - What each gives, of slices of every length that matters, is what the
//!   model says, in the interpreter and compiled.
//! - A `match` is accepted without a `_` exactly where the model finds no
//!   slice that no arm matches, trying each up to a length past which none
//!   can differ (lemma E1); what a refusal says isn't covered isn't; and
//!   an arm is said to be unreachable exactly where no slice gets to it.
//! - An arm knows how long its slice is, and no more: indexing below the
//!   shortest that gets to it is accepted where the patterns go by length
//!   alone, and indexing one further is always refused (lemma R1).
//! - What's written through the parts of a `&mut [u8]` is where the model
//!   has them: no two are the same value (lemma B1).
//!
//! They're about what programs mean, the same on every platform, so they
//! run on Linux alone.

use crate::cores::on_all_cores;
use std::path::Path;

struct Rng(u64);

impl Rng {
    /// Less than `n`, more than 0 of them.
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }

    fn of(seed: u64) -> Rng {
        let mut rng = Rng((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        (0..4).for_each(|_| {
            rng.below(2);
        });
        rng
    }
}

/// A type of values: its name, one of each value a pattern here can tell
/// from the others, as T writes and shows it, and patterns, each with
/// which of those it matches.
struct Elem {
    ty: &'static str,
    values: &'static [&'static str],
    pats: &'static [(&'static str, &'static [usize])],
}

const ELEMS: [Elem; 5] = [
    Elem {
        ty: "bool",
        values: &["false", "true"],
        pats: &[("true", &[1]), ("false", &[0]), ("true | false", &[0, 1])],
    },
    // 3 stands for all the greater ones.
    Elem {
        ty: "u8",
        values: &["0", "1", "2", "3"],
        pats: &[
            ("0", &[0]),
            ("1..=2", &[1, 2]),
            ("0 | 2", &[0, 2]),
            ("1..", &[1, 2, 3]),
            ("..=1", &[0, 1]),
        ],
    },
    Elem {
        ty: "Option<bool>",
        values: &["None", "Some(false)", "Some(true)"],
        pats: &[
            ("None", &[0]),
            ("Some(_)", &[1, 2]),
            ("Some(true)", &[2]),
            ("None | Some(false)", &[0, 1]),
        ],
    },
    Elem {
        ty: "(bool, bool)",
        values: &[
            "(false, false)",
            "(false, true)",
            "(true, false)",
            "(true, true)",
        ],
        pats: &[
            ("(true, _)", &[2, 3]),
            ("(_, false)", &[0, 2]),
            ("(true, true) | (false, _)", &[0, 1, 3]),
            ("(..)", &[0, 1, 2, 3]),
        ],
    },
    // Two are the most its patterns name, so three are as two.
    Elem {
        ty: "&[bool]",
        values: &[
            "[]",
            "[false]",
            "[true]",
            "[false, false]",
            "[false, true]",
            "[true, false]",
            "[true, true]",
        ],
        pats: &[
            ("[]", &[0]),
            ("[true, ..]", &[2, 5, 6]),
            ("[.., false]", &[1, 3, 5]),
            ("[_]", &[1, 2]),
            ("[_, _, ..]", &[3, 4, 5, 6]),
            ("[false, ..] | []", &[0, 1, 3, 4]),
        ],
    },
];

/// A pattern of one of a slice's values.
#[derive(Clone, Copy, Debug, PartialEq)]
enum One {
    Wild,
    /// Binds it.
    Bind,
    /// `Elem::pats`'s.
    Is(usize),
}

/// A slice's pattern: of its first values, and, with a `..`, whether that
/// has a name, and of its last.
#[derive(Clone, Debug)]
struct Pat {
    front: Vec<One>,
    rest: Option<(bool, Vec<One>)>,
}

impl Pat {
    /// `rich`: with names, and patterns that look at values.
    fn random(rng: &mut Rng, elem: &Elem, rich: bool) -> Pat {
        let mut some = |most: usize| -> Vec<One> {
            let n = rng.below(most + 1);
            let one = |rng: &mut Rng| match rng.below(4) {
                0 if rich => One::Bind,
                1 | 2 if rich => One::Is(rng.below(elem.pats.len())),
                _ => One::Wild,
            };
            (0..n).map(|_| one(rng)).collect()
        };
        let front = some(3);
        let back = some(2);
        let rest = (rng.below(3) > 0).then(|| (rich && rng.below(2) == 0, back));
        Pat { front, rest }
    }

    fn named(&self) -> usize {
        self.front.len() + self.rest.as_ref().map_or(0, |(_, back)| back.len())
    }

    /// Of each value of a slice of `len` that it has a pattern for, where
    /// it is, if it matches one so long.
    fn placed(&self, len: usize) -> Option<Vec<(usize, One)>> {
        let fits = match self.rest {
            Some(_) => len >= self.named(),
            None => len == self.named(),
        };
        let back = self.rest.iter().flat_map(|(_, back)| back);
        let last = |(i, one): (usize, &One)| (len - self.named() + self.front.len() + i, *one);
        fits.then(|| {
            (self.front.iter().copied().enumerate())
                .chain(back.enumerate().map(last))
                .collect()
        })
    }

    fn matches(&self, elem: &Elem, s: &[usize]) -> bool {
        self.placed(s.len()).is_some_and(|placed| {
            placed.iter().all(|(i, one)| match one {
                One::Is(p) => elem.pats[*p].1.contains(&s[*i]),
                _ => true,
            })
        })
    }

    /// The names it binds, each with where its values are in a slice of
    /// `len`, which it matches, and whether it's one value: `a0`, `a1` ..
    /// and `r`.
    fn binds(&self, len: usize) -> Vec<(String, std::ops::Range<usize>, bool)> {
        let placed = self.placed(len).expect("a slice it matches");
        let mut out = Vec::new();
        for (i, one) in placed {
            if one == One::Bind {
                out.push((format!("a{}", out.len()), i..i + 1, true));
            }
        }
        if let Some((true, back)) = &self.rest {
            out.push(("r".to_string(), self.front.len()..len - back.len(), false));
        }
        out
    }

    fn text(&self, elem: &Elem) -> String {
        let mut bound = 0;
        let mut one = |one: &One| match one {
            One::Wild => "_".to_string(),
            One::Is(p) => elem.pats[*p].0.to_string(),
            One::Bind => {
                bound += 1;
                format!("a{}", bound - 1)
            }
        };
        let mut parts: Vec<String> = self.front.iter().map(&mut one).collect();
        if let Some((name, back)) = &self.rest {
            parts.push(if *name { "r @ .." } else { ".." }.to_string());
            parts.extend(back.iter().map(&mut one));
        }
        format!("[{}]", parts.join(", "))
    }
}

/// An arm: its alternatives, which bind nothing if there's more than one,
/// and whether it has a guard, `if k`.
#[derive(Clone, Debug)]
struct Arm {
    alts: Vec<Pat>,
    guard: bool,
}

impl Arm {
    fn random(rng: &mut Rng, elem: &Elem, guards: bool) -> Arm {
        let alts = match rng.below(4) {
            0 => {
                let mut alts = vec![Pat::random(rng, elem, true), Pat::random(rng, elem, true)];
                for alt in &mut alts {
                    let back = alt.rest.iter_mut().flat_map(|(name, back)| {
                        *name = false;
                        back.iter_mut()
                    });
                    (alt.front.iter_mut().chain(back))
                        .filter(|one| **one == One::Bind)
                        .for_each(|one| *one = One::Wild);
                }
                alts
            }
            _ => vec![Pat::random(rng, elem, true)],
        };
        Arm {
            alts,
            guard: guards && rng.below(4) == 0,
        }
    }

    fn matches(&self, elem: &Elem, s: &[usize]) -> bool {
        self.alts.iter().any(|p| p.matches(elem, s))
    }

    fn text(&self, elem: &Elem) -> String {
        let alts: Vec<String> = self.alts.iter().map(|p| p.text(elem)).collect();
        alts.join(" | ")
    }
}

fn arms(rng: &mut Rng, elem: &Elem, guards: bool) -> Vec<Arm> {
    let n = 1 + rng.below(5);
    (0..n).map(|_| Arm::random(rng, elem, guards)).collect()
}

/// A length that no slice longer than is told from it by `arms`: longer
/// than any with no `..`, and as long as the most first and the most last
/// values named together.
fn longest(arms: &[Arm]) -> usize {
    let pats = || arms.iter().flat_map(|a| &a.alts);
    let exact = (pats().filter(|p| p.rest.is_none()))
        .map(|p| p.named() + 1)
        .max();
    let front = pats().map(|p| p.front.len()).max().unwrap_or(0);
    let back = pats().map(|p| p.named() - p.front.len()).max().unwrap_or(0);
    exact.unwrap_or(0).max(front + back)
}

/// Every slice of up to `most` of `elem`'s values, shortest first.
fn slices(elem: &Elem, most: usize) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new()];
    let mut from = 0;
    for _ in 0..most {
        let to = out.len();
        for i in from..to {
            for v in 0..elem.values.len() {
                let mut s = out[i].clone();
                s.push(v);
                out.push(s);
            }
        }
        from = to;
    }
    out
}

/// `s` as T shows it, and writes it.
fn shown(elem: &Elem, s: &[usize]) -> String {
    let values: Vec<&str> = s.iter().map(|v| elem.values[*v]).collect();
    format!("[{}]", values.join(", "))
}

/// Statements that make `name` a slice of `s`.
fn made(elem: &Elem, name: &str, s: &[usize]) -> String {
    if elem.ty != "&[bool]" {
        return format!("let {name}: &[{}] = &{};", elem.ty, shown(elem, s));
    }
    // Each value in it is a slice, not a reference to an array.
    let mut out = String::new();
    for (i, v) in s.iter().enumerate() {
        out += &format!("let {name}_{i}: &[bool] = &{}; ", elem.values[*v]);
    }
    let names: Vec<String> = (0..s.len()).map(|i| format!("{name}_{i}")).collect();
    out + &format!("let {name}: &[&[bool]] = &[{}];", names.join(", "))
}

/// Where the slice that's matched is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    Itself,
    BehindTwo,
    InOption,
    InTuple,
    InStruct,
    /// A chain of `if let`s.
    IfLet,
}

const ATS: [At; 6] = [
    At::Itself,
    At::BehindTwo,
    At::InOption,
    At::InTuple,
    At::InStruct,
    At::IfLet,
];

/// A function `name` of a slice `s`, and of `k` for its guards, that says
/// which arm `s` got to and what that bound, or `none`.
fn function(name: &str, elem: &Elem, arms: &[Arm], at: At) -> String {
    let ty = elem.ty;
    let (around, on) = match at {
        At::Itself | At::IfLet => (["", ""], "s"),
        At::BehindTwo => (["", ""], "&s"),
        At::InOption => (["Some(", ")"], "Some(s)"),
        At::InTuple => (["(", ", _)"], "(s, k)"),
        At::InStruct => (["In { s: ", ", .. }"], "(In { s, k })"),
    };
    let says = |arm: &Arm, i: usize| {
        let mut says = format!("String::of(&f\"{i}");
        let len = arm.alts[0].named();
        for (bound, ..) in arm.alts[0].binds(len) {
            says += &format!(" {bound}={{{bound}:?}}");
        }
        says + "\")"
    };
    let mut body = String::new();
    for (i, arm) in arms.iter().enumerate() {
        let alts: Vec<String> = (arm.alts.iter())
            .map(|p| format!("{}{}{}", around[0], p.text(elem), around[1]))
            .collect();
        let pat = alts.join(" | ");
        let says = says(arm, i);
        body += &match at {
            At::IfLet => {
                let guard = if arm.guard { " && k" } else { "" };
                format!("if let {pat} = s{guard} {{ {says} }} else ")
            }
            _ => {
                let guard = if arm.guard { " if k" } else { "" };
                format!("        {pat}{guard} => {says},\n")
            }
        };
    }
    let body = match at {
        At::IfLet => format!("    {body}{{ String::of(&\"none\") }}\n"),
        _ => format!("    match {on} {{\n{body}        _ => String::of(&\"none\"),\n    }}\n"),
    };
    format!("fn {name}(s: &[{ty}], k: bool) -> String with alloc {{\n{body}}}\n")
}

/// What `function` of `arms` gives of `s`.
fn says(elem: &Elem, arms: &[Arm], s: &[usize], k: bool) -> String {
    let got = (arms.iter().enumerate()).find(|(_, a)| (k || !a.guard) && a.matches(elem, s));
    let Some((i, arm)) = got else {
        return "none".to_string();
    };
    let mut out = i.to_string();
    if let [p] = &arm.alts[..] {
        for (name, at, one) in p.binds(s.len()) {
            out += &match one {
                true => format!(" {name}={}", elem.values[s[at.start]]),
                false => format!(" {name}={}", shown(elem, &s[at])),
            };
        }
    }
    out
}

const LINTS: &str = "#![allow(unreachable_patterns, unused_variables, dead_code)]\n";

/// What a program prints, run by the interpreter, or why it isn't run.
fn run(src: &str) -> Result<String, String> {
    let checked = t_lang::check_source(src);
    let program = match checked.result {
        Ok(p) => p,
        Err(e) => return Err(e.render_in(&checked.sources)),
    };
    let lowered = program.lower();
    let ran = std::panic::catch_unwind(|| {
        let mut terminal = t_lang::interp::Captured::default();
        let _ = t_lang::interp::run(&lowered, &mut terminal);
        terminal.out
    });
    match ran {
        Ok(out) => Ok(String::from_utf8_lossy(&out).to_string()),
        Err(panic) => Err((panic.downcast_ref::<String>().cloned())
            .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()),
    }
}

/// What a program prints, compiled and run.
fn native(name: &str, src: &str) -> Result<String, String> {
    let read = |p: &Path| t_lang::no_files(p);
    let options = t_lang::cgen::Options {
        lines: false,
        target: t_lang::Target::Hosted,
        release: false,
    };
    let c = (t_lang::build_c(Path::new("slices.t"), src, &read, options).result)
        .map_err(|e| format!("didn't build: {}", e.message))?;
    let dir = std::env::temp_dir().join(format!("t-lang-slices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(name);
    crate::kept::keep_what_the_compiler_makes();
    t_lang::cgen::compile(&c, &exe, t_lang::Target::Hosted)
        .map_err(|e| format!("didn't compile: {}", String::from(e)))?;
    let out = std::process::Command::new(&exe).output().unwrap();
    let _ = std::fs::remove_file(&exe);
    match out.status.success() {
        true => Ok(String::from_utf8(out.stdout).unwrap()),
        false => Err(String::from_utf8_lossy(&out.stderr).to_string()),
    }
}

/// The first line of `got` that isn't `want`'s.
fn differs(got: &str, want: &str) -> Option<String> {
    let mut lines = got.lines().zip(want.lines());
    match lines.find(|(g, w)| g != w) {
        Some((g, w)) => Some(format!("`{g}`, not `{w}`")),
        None if got == want => None,
        None => Some("fewer lines, or more".to_string()),
    }
}

/// A program of several random `match`es of slices, and what it prints.
fn matching(seed: u64) -> (String, String) {
    let mut rng = Rng::of(seed);
    let (mut fns, mut main, mut want) = (String::new(), String::new(), String::new());
    for f in 0..16 {
        let elem = &ELEMS[rng.below(ELEMS.len())];
        let arms = arms(&mut rng, elem, true);
        let at = ATS[rng.below(ATS.len())];
        fns += &function(&format!("f{f}"), elem, &arms, at).replace("In {", &format!("In{f} {{"));
        if at == At::InStruct {
            let ty = elem.ty.replace('&', "&'a ");
            fns += &format!("#[derive(Discard)]\nstruct In{f}<'a> {{ s: &'a [{ty}], k: bool }}\n");
        }
        // Slices of each length, not every one.
        for len in 0..=longest(&arms) + 1 {
            for _ in 0..3 {
                let s: Vec<usize> = (0..len).map(|_| rng.below(elem.values.len())).collect();
                let k = rng.below(2) == 0;
                main += &format!(
                    "    {{ {} out.line(&f{f}(s, {k}))?; }}\n",
                    made(elem, "s", &s)
                );
                want += &format!("{}\n", says(elem, &arms, &s, k));
            }
        }
    }
    let src = format!(
        "{LINTS}use alloc::string::String;\n{fns}
fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let mut out = os.stdout;
{main}    Ok(())
}}
"
    );
    (src, want)
}

#[test]
fn slices_match_as_the_model_says() {
    let seeds: Vec<u64> = (0..48).collect();
    let off: Vec<String> = on_all_cores(&seeds, |&seed| {
        let (src, want) = matching(seed);
        let off = match run(&src) {
            Ok(got) => differs(&got, &want),
            Err(e) => Some(e),
        };
        off.map(|why| format!("{seed}: {why}\n{src}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

#[test]
fn slices_match_compiled_as_the_model_says() {
    let seeds: Vec<u64> = (0..8).collect();
    let off: Vec<String> = on_all_cores(&seeds, |&seed| {
        let (src, want) = matching(seed);
        let off = match native(&format!("matching-{seed}"), &src) {
            Ok(got) => differs(&got, &want),
            Err(e) => Some(e),
        };
        off.map(|why| format!("{seed}: {why}\n{src}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// A program of one `match` of `arms`, each on a line of its own from the
/// third.
fn alone(elem: &Elem, arms: &[Arm], last: &str) -> String {
    let mut out = format!(
        "fn f(s: &[{}], k: bool) -> u8 with {{}} {{\n    match s {{\n",
        elem.ty
    );
    for (i, arm) in arms.iter().enumerate() {
        let guard = if arm.guard { " if k" } else { "" };
        out += &format!("        {}{guard} => {i},\n", arm.text(elem));
    }
    out + last + "    }\n}\n\nfn main() {}\n"
}

/// The lines of the arms of `src` said to be unreachable, or why it's
/// refused.
fn unreachable(src: &str) -> Result<Vec<u32>, String> {
    let checked = t_lang::check_source(src);
    if let Err(e) = checked.result {
        return Err(e.message);
    }
    let said = (checked.warnings.iter()).filter(|w| w.message.starts_with("unreachable pattern"));
    Ok(said
        .map(|w| checked.sources.local(w.span).1.start)
        .map(|at| src[..at].matches('\n').count() as u32)
        .collect())
}

/// What's wrong with what the checker says of `arms`, if anything is, and
/// whether they cover every slice.
fn cover(elem: &Elem, arms: &[Arm]) -> (bool, Option<String>) {
    let all = slices(elem, longest(arms));
    let reach = |s: &Vec<usize>| (arms.iter()).position(|a| !a.guard && a.matches(elem, s));
    let taken: Vec<Option<usize>> = all.iter().map(reach).collect();
    let covered = taken.iter().all(Option::is_some);
    // An arm is got to by a slice it matches that none before it takes,
    // guards aside.
    let dead: Vec<u32> = (0..arms.len())
        .filter(|i| {
            !(all.iter().zip(&taken))
                .any(|(s, t)| arms[*i].matches(elem, s) && t.is_none_or(|t| t >= *i))
        })
        .map(|i| i as u32 + 2)
        .collect();
    let one_alt = |line: &u32| arms[*line as usize - 2].alts.len() == 1;
    let said = |src: &str| match unreachable(src) {
        // Part of an arm may be unreachable where the arm isn't.
        Ok(said) => {
            let missed: Vec<&u32> = dead.iter().filter(|l| !said.contains(l)).collect();
            let extra: Vec<&u32> = (said.iter())
                .filter(|l| (**l as usize) < arms.len() + 2)
                .filter(|l| {
                    one_alt(l) && !dead.contains(l) && !partly(elem, &arms[**l as usize - 2])
                })
                .collect();
            (!missed.is_empty() || !extra.is_empty())
                .then(|| format!("lines {dead:?} are unreachable, not {said:?}\n{src}"))
        }
        Err(e) => Some(format!("refused: {e}\n{src}")),
    };
    let src = alone(elem, arms, "");
    let off = match (covered, unreachable(&src)) {
        (true, _) => said(&src),
        (false, Ok(_)) => Some(format!("accepted, though it isn't exhaustive\n{src}")),
        // What it says isn't covered: an arm of that is got to, and with
        // it and a `_` it's accepted.
        (false, Err(e)) => match e.split('`').nth(3) {
            Some(missing) if e.contains("not covered") => {
                let last = format!("        {missing} => 98,\n        _ => 99,\n");
                let src = alone(elem, arms, &last);
                let at = arms.len() as u32 + 2;
                match unreachable(&src) {
                    Ok(said) if said.contains(&at) => {
                        Some(format!("`{missing}` is covered\n{src}"))
                    }
                    Ok(_) => said(&src),
                    Err(e) => Some(format!("`{missing}` isn't a pattern: {e}\n{src}")),
                }
            }
            _ => Some(format!("refused: {e}\n{src}")),
        },
    };
    (covered, off)
}

/// Does `arm` have an or-pattern among its values, part of which may be
/// unreachable where the arm isn't?
fn partly(elem: &Elem, arm: &Arm) -> bool {
    arm.text(elem).contains('|')
}

#[test]
fn slices_are_covered_as_the_model_says() {
    let seeds: Vec<u64> = (0..1200).collect();
    let found = on_all_cores(&seeds, |&seed| {
        let mut rng = Rng::of(seed ^ 0xC0FE);
        let elem = &ELEMS[rng.below(ELEMS.len())];
        let mut arms = arms(&mut rng, elem, true);
        // Few random ones cover everything: half are finished with arms of
        // lengths alone, one of which may be left out.
        if rng.below(2) == 0 {
            let most = rng.below(3);
            for n in 0..=most {
                let front = vec![One::Wild; n];
                let rest = (n == most).then(|| (false, Vec::new()));
                if rng.below(8) > 0 {
                    arms.push(Arm {
                        alts: vec![Pat { front, rest }],
                        guard: false,
                    });
                }
            }
        }
        let (covered, off) = cover(elem, &arms);
        (covered, off.map(|why| format!("{seed}: {why}")))
    });
    let covered = found.iter().filter(|(covered, _)| *covered).count();
    assert!(
        covered > 300 && covered < 900,
        "{covered} of {} cover every slice: too few of one kind to say",
        found.len()
    );
    let off: Vec<String> = found.into_iter().filter_map(|(_, off)| off).collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}

/// The lengths of the slices that get to arm `i` of `arms`, up to one more
/// than `longest`, shortest first.
fn lengths(elem: &Elem, arms: &[Arm], i: usize) -> Vec<usize> {
    let mut out: Vec<usize> = (slices(elem, longest(arms) + 1).iter())
        // Where its guard held, so would theirs have.
        .filter(|s| {
            let taken = |a: &Arm| (!a.guard || arms[i].guard) && a.matches(elem, s);
            arms[i].matches(elem, s) && !arms[..i].iter().any(taken)
        })
        .map(Vec::len)
        .collect();
    out.dedup();
    out
}

/// A program of one `match` of `arms`, whose arm `i` gives `value`, of the
/// slice `s` and the name `r` of its rest, and whose last is `_`.
fn reads(elem: &Elem, arms: &[Arm], i: usize, value: &str) -> String {
    let ty = elem.ty.replace('&', "&'a ");
    let mut out = format!(
        "{LINTS}fn f<'a>(s: &'a [{ty}], o: &'a {ty}, k: bool) -> &'a {ty} with {{}} {{\n    \
         match s {{\n"
    );
    for (j, arm) in arms.iter().enumerate() {
        let guard = if arm.guard { " if k" } else { "" };
        let value = if i == j { value } else { "o" };
        out += &format!("        {}{guard} => {value},\n", arm.text(elem));
    }
    out + "        _ => o,\n    }\n}\n\nfn main() {}\n"
}

#[test]
fn an_arm_knows_how_long_its_slice_is() {
    let seeds: Vec<u64> = (0..500).collect();
    let found = on_all_cores(&seeds, |&seed| {
        let mut rng = Rng::of(seed ^ 0x1E46);
        let elem = &ELEMS[rng.below(ELEMS.len())];
        // Half go by length alone, which the checker knows exactly.
        let exact = rng.below(2) == 0;
        let mut arms = arms(&mut rng, elem, !exact);
        if exact {
            for p in arms.iter_mut().flat_map(|a| &mut a.alts) {
                *p = Pat::random(&mut rng, elem, false);
            }
        }
        let i = rng.below(arms.len());
        // One it can name what's left in.
        if let [
            Pat {
                rest: Some((name, _)),
                ..
            },
        ] = &mut arms[i].alts[..]
        {
            *name = true;
        }
        let lens = lengths(elem, &arms, i);
        let Some(&least) = lens.first() else {
            return (0, None);
        };
        let mut asked = vec![(format!("&s[{least}]"), false)];
        if least > 0 {
            asked.push((format!("&s[{}]", least - 1), true));
        }
        if let [
            p @ Pat {
                rest: Some((true, _)),
                ..
            },
        ] = &arms[i].alts[..]
        {
            let (front, named) = (p.front.len(), p.named());
            asked.push((format!("&s[r.len() + {named}]"), false));
            asked.push((
                format!("if 0 < r.len() {{ &s[{named}] }} else {{ o }}"),
                true,
            ));
            // Where there can be some left.
            if lens.iter().any(|n| *n > named) {
                asked.push((
                    format!("if 0 < r.len() {{ &s[r.len() + {named}] }} else {{ o }}"),
                    false,
                ));
            }
            asked.push((format!("&r[{}]", least - named), false));
            if front > 0 {
                asked.push((format!("&s[r.len() + {}]", front - 1), true));
            }
        }
        for (value, honest) in &asked {
            let src = reads(elem, &arms, i, value);
            let checked = t_lang::check_source(&src);
            let off = match (honest, checked.result) {
                (true, Ok(_)) => None,
                // More than lengths is known here, if not to the checker.
                (true, Err(e)) if !exact && e.message.contains("can't prove") => None,
                (true, Err(e)) => Some(e.render_in(&checked.sources)),
                (false, Err(e)) if e.message.contains("can't prove `i < self.len()`") => None,
                (false, Err(e)) => Some(e.render_in(&checked.sources)),
                (false, Ok(_)) => Some("accepted, though a slice there may be shorter".to_string()),
            };
            if let Some(why) = off {
                return (0, Some(format!("{seed}, arm {i}, `{value}`: {why}\n{src}")));
            }
        }
        (asked.len(), None)
    });
    let asked: usize = found.iter().map(|(n, _)| n).sum();
    let off: Vec<String> = found.into_iter().filter_map(|(_, off)| off).collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
    assert!(asked > 1000, "only {asked} asked");
}

/// A program of functions that each write through every part a pattern
/// binds of a `&mut [u8]`, and what it prints.
fn writing(seed: u64) -> (String, String) {
    let elem = &ELEMS[1];
    let mut rng = Rng::of(seed ^ 0x3717E);
    let (mut fns, mut main, mut want) = (String::new(), String::new(), String::new());
    for f in 0..16 {
        let mut p = Pat::random(&mut rng, elem, true);
        // Bind what it can: that's what's tried.
        let back = p.rest.iter_mut().flat_map(|(_, back)| back);
        for one in p.front.iter_mut().chain(back) {
            if rng.below(3) > 0 {
                *one = One::Bind;
            }
        }
        let names = p.binds(p.named());
        // Each while the others are held, in an order of its own.
        let mut order: Vec<usize> = (0..names.len()).collect();
        (1..order.len()).for_each(|i| order.swap(i, rng.below(i + 1)));
        let writes: String = (order.iter().chain(&order))
            .map(|&j| match &names[j] {
                (name, _, true) => format!("*{name} = {}; ", 100 + j),
                (name, ..) => format!("for x in {name}.iter_mut() {{ *x = {}; }} ", 100 + j),
            })
            .collect();
        fns += &format!(
            "fn w{f}(s: &mut [u8]) {{\n    if let {} = s {{ {writes}}}\n}}\n",
            p.text(elem)
        );
        for len in 0..=p.named() + 2 {
            let mut s: Vec<usize> = (0..len).map(|_| rng.below(4)).collect();
            main += &format!(
                "    {{ let mut a: [u8; {len}] = {}; w{f}(a.as_mut_slice()); out.line(&f\"{{a:?}}\")?; }}\n",
                shown(elem, &s)
            );
            if p.matches(elem, &s) {
                for (j, (_, at, _)) in p.binds(len).into_iter().enumerate() {
                    s[at].fill(100 + j);
                }
            }
            want += &format!("{s:?}\n");
        }
    }
    let src = format!(
        "{LINTS}{fns}
fn main(os: std::Os) -> Result<(), std::io::Error> {{
    let mut out = os.stdout;
{main}    Ok(())
}}
"
    );
    (src, want)
}

#[test]
fn parts_are_written_where_the_model_has_them() {
    let seeds: Vec<u64> = (0..24).collect();
    let off: Vec<String> = on_all_cores(&seeds, |&seed| {
        let (src, want) = writing(seed);
        let compiled = seed % 4 == 0;
        let got = match compiled {
            true => native(&format!("writing-{seed}"), &src),
            false => run(&src),
        };
        let off = match got {
            Ok(got) => differs(&got, &want),
            Err(e) => Some(e),
        };
        off.map(|why| format!("{seed}: {why}\n{src}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(off.is_empty(), "{} off:\n\n{}", off.len(), off.join("\n\n"));
}
