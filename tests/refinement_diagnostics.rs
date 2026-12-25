//! Failed proofs retain their conservative meaning and explain what the
//! programmer would need to establish, using current source values.

use t_lang::error::{Error, Span};

fn rejected(src: &str) -> (Error, String) {
    let checked = t_lang::check_source(src);
    let error = checked.result.unwrap_err();
    let rendered = error.render_in(&checked.sources);
    (error, rendered)
}

#[test]
fn arithmetic_explains_the_obligation_and_available_facts() {
    let (_, rendered) =
        rejected("fn inc(n: i64) -> i64 with {} { n + 1 }\nfn main() { let _ = inc(0); }");
    for text in [
        "`+` may panic",
        "required condition:",
        "n <= 9223372036854775806",
        "known here:",
        "n <= 9223372036854775807",
        "this does not show that it is false",
    ] {
        assert!(rendered.contains(text), "missing {text:?}:\n{rendered}");
    }
    assert!(!rendered.contains("Lin {"), "{rendered}");
    assert_eq!(rendered.matches("-->").count(), 1, "{rendered}");
    assert!(
        rendered.contains("= note: required condition:"),
        "{rendered}"
    );
}

#[test]
fn indexing_identifies_the_missing_upper_bound() {
    let (_, rendered) = rejected(
        "fn at(s: &[i64], i: usize) -> i64 { s[i] }\nfn main() { let a: [i64; 1] = [1]; let _ = at(a.as_slice(), 0); }",
    );
    assert!(
        rendered.contains("required condition: i < s.len()"),
        "{rendered}"
    );
    assert!(rendered.contains("known here: 0 <= i"), "{rendered}");
    assert!(!rendered.contains("counterexample"), "{rendered}");
}

#[test]
fn unsupported_reasoning_differs_from_solver_arithmetic_overflow() {
    let (_, nonlinear) = rejected(
        "fn cube(n: { n: i64 | n >= 0 && n < 10 }) -> i64 with {} { n * n * n }\nfn main() { let _ = cube(0); }",
    );
    assert!(
        nonlinear.contains("products of two unknowns"),
        "{nonlinear}"
    );
    assert!(
        !nonlinear.contains("solver's checked integer arithmetic range"),
        "{nonlinear}"
    );

    let (_, arithmetic) = rejected(include_str!("t/err_refine_solver_coefficient_min.t"));
    assert!(
        arithmetic.contains("solver's checked integer arithmetic range"),
        "{arithmetic}"
    );
    assert!(
        !arithmetic.contains("this does not show that it is false"),
        "{arithmetic}"
    );
}

#[test]
fn overflow_while_building_the_obligation_keeps_its_reason() {
    let (_, rendered) = rejected(
        "\
fn huge(x: i64) -> { r: i64 | r * 9223372036854775807 * 9223372036854775807 * 4 > 0 } { x }
fn main() { let _ = huge(0); }
",
    );
    assert!(
        rendered.contains("solver's checked integer arithmetic range"),
        "{rendered}"
    );
    assert!(!rendered.contains("products of two unknowns"), "{rendered}");
}

#[test]
fn mutation_and_mutable_lending_explain_lost_facts_at_the_source_event() {
    for (src, cause) in [
        (
            include_str!("t/err_soundness_refine_place_assign.t"),
            "assignment",
        ),
        (
            include_str!("t/err_soundness_refine_place_pass_mut.t"),
            "mutable lending",
        ),
        (
            include_str!("t/err_soundness_measure_pop.t"),
            "mutable lending",
        ),
    ] {
        let (error, rendered) = rejected(src);
        let note = error.notes.iter().find(|(_, n)| n.starts_with(cause));
        assert!(note.is_some(), "{rendered}");
        let (span, message) = note.unwrap();
        assert_ne!(*span, error.span, "{rendered}");
        assert!(
            message.contains("invalidated facts about the previous value"),
            "{rendered}"
        );
        if cause == "assignment" {
            assert!(message.contains("`p.x`"), "{rendered}");
            // The old branch fact must not be described as true of p.x now.
            assert!(
                !error
                    .notes
                    .iter()
                    .any(|(_, n)| n.starts_with("known here:") && n.contains("0 < p.x")),
                "{rendered}"
            );
        }
    }
}

#[test]
fn invalidation_in_a_nonreaching_branch_is_not_reported() {
    let (_, rendered) = rejected(
        "\
fn zero(x: &mut i64) { *x = 0; }
fn f(mut x: i64, take: bool) -> i64 with {} {
    if take { zero(&mut x); return 0; }
    10 / x
}
fn main() { let _ = f(0, false); }
",
    );
    assert!(rendered.contains("required condition:"), "{rendered}");
    assert!(
        !rendered.contains("mutable lending invalidated"),
        "{rendered}"
    );
}

#[test]
fn shadowing_does_not_present_a_fact_about_the_old_binding_as_current() {
    let (error, rendered) = rejected(
        "\
fn positive(x: { x: i64 | x > 0 }) { let _ = x; }
fn f(x: { x: i64 | x > 0 }) { let x = x - 1; positive(x); }
fn main() { f(1); }
",
    );
    assert!(rendered.contains("required condition: 0 < x"), "{rendered}");
    assert!(
        !error
            .notes
            .iter()
            .any(|(_, n)| n.starts_with("known here:") && n.contains("0 < x")),
        "{rendered}"
    );
}

#[test]
fn loops_explain_which_change_invalidated_the_entry_facts() {
    for (src, place, cause, operation, header) in [
        (
            include_str!("t/err_soundness_refine_place_loop.t"),
            "p.x",
            "assignment",
            "p.x = 0",
            "while ",
        ),
        (
            include_str!("t/err_soundness_refine_place_short_loop.t"),
            "p",
            "mutable lending",
            "zero(&mut p)",
            "while ",
        ),
        (
            include_str!("t/err_soundness_measure_loop.t"),
            "s",
            "assignment",
            "s = core::slice::empty()",
            "while ",
        ),
        (
            include_str!("t/err_soundness_measure_loop_lend.t"),
            "*l",
            "mutable lending",
            "l.pop()",
            "while ",
        ),
        (
            include_str!("t/err_soundness_refine_loop_div.t"),
            "d",
            "assignment",
            "d = 0",
            "loop ",
        ),
        (
            include_str!("t/err_refine_loop_for_diagnostic.t"),
            "d",
            "assignment",
            "d = 0",
            "for",
        ),
    ] {
        let checked = t_lang::check_source(src);
        let error = checked.result.unwrap_err();
        let rendered = error.render_in(&checked.sources);
        let change = error
            .notes
            .iter()
            .find(|(_, note)| note.contains("in this loop may change"));
        let (span, note) = change.unwrap_or_else(|| panic!("{rendered}"));
        assert!(
            note.contains(cause) && note.contains(&format!("`{place}`")),
            "{rendered}"
        );
        assert!(
            checked.sources.text()[span.start..span.end].contains(operation),
            "{rendered}"
        );
        assert!(
            error.notes.iter().any(|(span, note)| {
                note.contains("not assumed for every iteration")
                    && checked.sources.text()[span.start..span.end].starts_with(header)
            }),
            "{rendered}"
        );
        assert!(
            !error
                .notes
                .iter()
                .any(|(_, note)| note.starts_with("known here:") && note.contains("0 < p.x")),
            "{rendered}"
        );
    }
}

// Of a `bool`, which nothing's guessed of (docs/130-one-way.md): an
// integer that's 1 as the loop starts is guessed to only go up, which
// holds where the loop never goes round, and the note is then at the
// assignment.
#[test]
fn loop_provenance_survives_restoring_the_state_after_a_break() {
    for loop_text in [
        "while stop { d = false; break; }",
        "loop { d = false; break; }",
    ] {
        let source = format!(
            "\
fn holds(d: {{ v: bool | v }}) {{ let _ = d; }}
fn f(stop: bool) {{ let _ = stop; let mut d = true; {loop_text} holds(d); }}
fn main() {{ f(false); }}
"
        );
        let (_, rendered) = rejected(&source);
        assert!(
            rendered.contains("assignment in this loop may change `d`"),
            "{rendered}"
        );
        assert!(
            rendered.contains("not assumed for every iteration"),
            "{rendered}"
        );
    }
}

#[test]
fn loop_provenance_is_relevant_and_restored_with_its_branch() {
    for source in [
        "fn f(d: i64, stop: bool) -> i64 with {} { let mut other: i64 = 1; while stop { other = 0; } let _ = other; 10 / d } fn main() { let _ = f(0, false); }",
        "fn f(mut d: i64, stop: bool) -> i64 with {} { if stop { while stop { d = 0; } return 0; } 10 / d } fn main() { let _ = f(0, false); }",
    ] {
        let (_, rendered) = rejected(source);
        assert!(rendered.contains("required condition:"), "{rendered}");
        assert!(!rendered.contains("in this loop may change"), "{rendered}");
        assert!(
            !rendered.contains("not assumed for every iteration"),
            "{rendered}"
        );
    }
}

// Of a `bool`, as above.
#[test]
fn changes_in_the_loop_condition_have_a_source_note() {
    let (_, rendered) = rejected(
        "\
fn clear(d: &mut bool) -> bool { *d = false; true }
fn holds(d: { v: bool | v }) { let _ = d; }
fn main() { let mut d = true; while clear(&mut d) { holds(d); } }
",
    );
    assert!(
        rendered.contains("mutable lending in this loop may change `d`"),
        "{rendered}"
    );
    assert!(
        rendered.contains("not assumed for every iteration"),
        "{rendered}"
    );
}

// The inner loop goes round, so the guess that `d` only goes up doesn't
// hold there (docs/130-one-way.md): one that never went round would keep
// it, and `positive(d)` would be proved.
#[test]
fn nested_loops_point_to_the_loop_that_forgot_the_reestablished_fact() {
    let checked = t_lang::check_source(
        "\
fn positive(d: { v: i64 | v > 0 }) { let _ = d; }
fn main() {
    let mut d = 1;
    let mut n: u8 = 0;
    loop {
        if d > 0 {
            while n < 2 { positive(d); d = 0; n = n + 1; }
        }
        break;
    }
}
",
    );
    let error = checked.result.unwrap_err();
    let rendered = error.render_in(&checked.sources);
    let loops: Vec<_> = error
        .notes
        .iter()
        .filter(|(_, note)| note.contains("not assumed for every iteration"))
        .collect();
    assert_eq!(loops.len(), 1, "{rendered}");
    let span = loops[0].0;
    assert!(
        checked.sources.text()[span.start..span.end].starts_with("while n < 2 { positive(d)"),
        "{rendered}"
    );
}

#[test]
fn loop_conditions_and_written_invariants_still_prove_and_run() {
    let run = t_lang::run_source(
        "\
fn guarded(mut d: i64) { while d > 0 { let _ = 10 / d; d = 0; } }
fn positive(d: { v: i64 | v > 0 }) { let _ = d; }
fn main() {
    guarded(1);
    let mut d: { v: i64 | v > 0 } = 1;
    let mut n: i64 = 0;
    while n < 2 { positive(d); d = 1; n = n + 1; }
}
",
    );
    assert!(run.result.is_ok(), "{:?}", run.result);
}

#[test]
fn changes_to_two_relevant_places_share_one_loop_note() {
    let (error, rendered) = rejected(
        "\
fn positive(d: { v: i64 | v > 0 }) { let _ = d; }
fn main() {
    let mut a = 1;
    let mut b = 1;
    while true { positive(a + b); a = 0; b = 0; }
}
",
    );
    assert_eq!(
        error
            .notes
            .iter()
            .filter(|(_, note)| note.contains("in this loop may change"))
            .count(),
        2,
        "{rendered}"
    );
    assert_eq!(
        error
            .notes
            .iter()
            .filter(|(_, note)| note.contains("not assumed for every iteration"))
            .count(),
        1,
        "{rendered}"
    );
}

#[test]
fn proof_details_survive_closure_effect_checking() {
    let (_, rendered) = rejected(
        "\
fn use_it<F: Fn(i64) -> i64 with {} + Discard>(f: F) { let _ = f(1); }
fn main() { use_it(|n| n + 1); }
",
    );
    assert!(rendered.contains("required condition:"), "{rendered}");
    assert!(rendered.contains("n <= 9223372036854775806"), "{rendered}");
}

#[test]
fn established_proofs_still_accept_and_run_under_the_soundness_oracle() {
    let run = t_lang::run_source(
        "\
fn inc(n: { n: i64 | n < 9223372036854775807 }) -> i64 { n + 1 }
fn at(s: &[i64], i: { i: usize | i < s.len() }) -> i64 { s[i] }
fn main() { let a: [i64; 1] = [41]; let _ = inc(41); let _ = at(a.as_slice(), 0); }
",
    );
    assert!(run.result.is_ok(), "{:?}", run.result);
}

#[test]
fn what_is_known_names_only_what_is_in_scope() {
    // The value `?` takes apart is bound only in its `match`'s arm: once
    // the arms meet, it's out of scope, and the explanation doesn't list
    // it among what's known, but what it says of `i`.
    let (_, rendered) = rejected(
        "fn small(n: usize) -> Option<{ v: usize | v < 4 }> {\n    if n < 4 { Some(n) } else { None }\n}\nfn next(n: usize) -> Option<{ v: usize | v < 4 }> {\n    let i = small(n)?;\n    Some(i + 1)\n}\nfn main() {}",
    );
    assert!(
        rendered.contains("known here: i <= 3; 0 <= i"),
        "{rendered}"
    );
    assert!(!rendered.contains("{try}"), "{rendered}");
}

#[test]
fn a_count_kept_in_a_for_says_what_was_guessed_of_it() {
    // A count kept by hand in a `for` over a bounded iterator that can't be
    // proved: the note at the `for` says what the checker guessed of it
    // (docs/123-counts-inferred.md), whether it held, and if it didn't,
    // where; and if no guess was kept, the invariant that would tie it to
    // what the iterator has left (step 117, t-aoc26's third day).
    let note = |src: &str| {
        let (error, rendered) = rejected(src);
        let notes: Vec<(Span, String)> = error.notes.clone();
        let count = (notes.iter()).find(|(_, n)| n.contains("this `for`"));
        (count.map(|(_, n)| n.clone()), notes.len(), rendered)
    };
    // It may go up by two: the guess didn't hold, at the body's `}`.
    let src = "fn count(s: &str) -> usize with {} {\n    let mut n: usize = 0;\n    for x in s.lines() {\n        n += 1;\n        if x.len() > 2 { n += 1; }\n    }\n    n\n}\nfn main() {}";
    let (n, _, rendered) = note(src);
    let n = n.unwrap_or_else(|| panic!("{rendered}"));
    for text in [
        "`n` counts up in this `for`",
        "may go up by more than one with each value the iterator gives",
        "an `invariant` on the loop can say what does",
    ] {
        assert!(n.contains(text), "missing {text:?}:\n{rendered}");
    }
    // At the `}` of the body, on the sixth line.
    let here = (rendered.split("note: here `n` may have gone up").nth(1))
        .unwrap_or_else(|| panic!("{rendered}"));
    let at = here.lines().nth(1).unwrap_or_default();
    assert!(at.ends_with(":6:5"), "{rendered}");
    // It held, of the iterator's name, but a `u32` may not hold what the
    // iterator had.
    let (n, _, rendered) = note(
        "fn count(s: &str) -> u32 with {} {\n    let mut h: u32 = 0;\n    for _l in lines: s.lines() { h += 1; }\n    h\n}\nfn main() {}",
    );
    let n = n.unwrap_or_else(|| panic!("{rendered}"));
    for text in [
        "`h` goes up by at most one with each value of this `for`",
        "at most what it was as the loop started plus what `lines` had at most then",
        "isn't known to keep it in `u32`",
    ] {
        assert!(n.contains(text), "missing {text:?}:\n{rendered}");
    }
    // Down from one less than the length.
    let (n, _, rendered) = note(
        "fn left(a: &[u8]) -> usize with {} {\n    if a.len() == 0 { return 0; }\n    let mut left = a.len() - 1;\n    for _x in a { left -= 1; }\n    left\n}\nfn main() {}",
    );
    let n = n.unwrap_or_else(|| panic!("{rendered}"));
    assert!(
        n.contains("at least what it was as the loop started less what the iterator had"),
        "{rendered}"
    );
    // Past the walks it takes (`err_soundness_counts_chain.t`), none is
    // kept: the note is what it was, the invariant to write.
    let (n, _, rendered) = note(
        "fn f(a: &[u8]) -> usize with {} {\n    let mut i: usize = 0;\n    let mut j1: usize = 0;\n    let mut j2: usize = 0;\n    let mut j3: usize = 0;\n    let mut j4: usize = 0;\n    let mut height: usize = 0;\n    for _x in a {\n        j4 = j3;\n        j3 = j2;\n        j2 = j1;\n        j1 = i;\n        if i < 1000 { i = i + 2; }\n        height += 1;\n    }\n    height + j4 % 2\n}\nfn main() {}",
    );
    let n = n.unwrap_or_else(|| panic!("{rendered}"));
    for text in [
        "`height` counts in this `for`",
        "`count()` and `enumerate()`",
        "for .. in it: .. invariant height + it.most() <= core::num::greatest::<usize>()",
    ] {
        assert!(n.contains(text), "missing {text:?}:\n{rendered}");
    }
    // Of an iterator that isn't bounded, `count()` would panic too: the
    // note is the one any loop has.
    let (n, _, rendered) = note(
        "#[derive(Discard)]\nstruct Ones {}\nimpl Iterator for Ones {\n    type Item = u8;\n    effect e = {};\n    fn next(&mut self) -> Option<u8> { Some(1) }\n}\nfn count() -> usize with {} {\n    let mut n: usize = 0;\n    for _x in (Ones {}) { n += 1; }\n    n\n}\nfn main() {}",
    );
    assert!(n.is_none(), "{rendered}");
    assert!(
        rendered.contains("facts from before this loop"),
        "{rendered}"
    );
    // Nor of a sum that isn't a count.
    let (n, _, rendered) = note(
        "fn total(s: &[u64]) -> u64 with {} {\n    let mut t: u64 = 0;\n    for x in s { t += *x; }\n    t\n}\nfn main() {}",
    );
    assert!(n.is_none(), "{rendered}");
    // And the hidden name of an iterator a `for` doesn't name is in none of
    // them.
    assert!(!rendered.contains("{for}"), "{rendered}");
}

/// A value a loop assigns before it reads it, `j4 = j3`, of what the loop
/// changes: nothing's known of what the assignment wrote over, which the
/// loop's head forgot, so it's said as the loop's change, with the loop's
/// note, not as one that invalidated facts about `j4`'s value before
/// (0.138.2 to 0.139.2 said so, once a body's first walk read each of a
/// loop's variables at its head). One that wrote over a value an
/// invariant is of did invalidate a fact, and says so.
#[test]
fn an_assignment_over_what_a_loop_forgot_is_the_loops_change() {
    let (_, rendered) = rejected(include_str!("t/err_soundness_counts_chain.t"));
    for text in [
        "required condition: j4 < a.len()",
        "assignment in this loop may change `j4`",
        "facts from before this loop are not assumed for every iteration",
    ] {
        assert!(rendered.contains(text), "missing {text:?}:\n{rendered}");
    }
    assert!(!rendered.contains("previous value"), "{rendered}");

    let (_, rendered) = rejected(include_str!("t/err_soundness_invariant_continue.t"));
    let text = "assignment invalidated facts about the previous value of `i`";
    assert!(rendered.contains(text), "missing {text:?}:\n{rendered}");
    assert!(!rendered.contains("in this loop may change"), "{rendered}");
}

/// Refusals, each a program and all its first error says, but for the note
/// that what couldn't be proved may still be true, which is there unless
/// another says that it isn't.
#[test]
fn a_refusal_says_what_it_wants_and_what_is_known() {
    // A list that takes eight, and says of each push whether it did.
    const RING: &str = "\
use alloc::list::List;
#[derive(Discard)]
struct Ring { items: List<u32> }
impl Ring {
    #[measure]
    fn len(&self) -> usize { self.items.len() }
    fn push(&mut self, n: u32) -> { ok: bool | ok == (old(self.len()) < 8) } with alloc
        ensures self.len() == old(self.len()) + 1 || old(self.len()) >= 8 {
        if self.items.len() < 8 { self.items.push(n); true } else { false }
    }
}
fn sure(ok: { b: bool | b }) with {} { let _ = ok; }
";
    for (what, before, src, message, notes) in [
        (
            "what's divided has its parentheses",
            "",
            "\
fn half(x: { x: u32 | (x + 1) / 2 == x }) with {} { let _ = x; }
fn f(x: u32) with {} { half(x); }
fn main() {}",
            "can't prove `(x + 1) / 2 == x` for argument `x` of `half`",
            &[
                "required condition: (x + 1) / 2 == x",
                "known here: 2 * ((x + 1) / 2) <= x + 1; x <= 2 * ((x + 1) / 2); 0 <= x; x <= 4294967295",
            ][..],
        ),
        (
            "a quotient multiplied has them, alone not",
            "",
            "\
fn f(x: u32) -> { r: u32 | r == 4 * (x / 4) && x / 4 < 9 } with {} { x }
fn main() {}",
            "can't prove `r == 4 * (x / 4) && x / 4 < 9` for the result of `f`",
            &[
                "required condition: x == 4 * (x / 4) && x / 4 <= 8",
                "known here: 4 * (x / 4) <= x; x <= 4 * (x / 4) + 3; 0 <= x; x <= 4294967295",
            ][..],
        ),
        (
            "false of the value given",
            "",
            "\
fn letter(i: { i: u8 | i < 26 }) with {} { let _ = i; }
fn main() { letter(30); }",
            "can't prove `i < 26` for argument `i` of `letter`",
            &[
                "required condition: i < 26",
                "this is false whenever the program gets here: the value is 30",
            ][..],
        ),
        (
            "false by what's known",
            "",
            "\
fn letter(i: { i: u8 | i < 26 }) with {} { let _ = i; }
fn f(n: u8) with {} { if n > 30 { letter(n); } }
fn main() {}",
            "can't prove `i < 26` for argument `i` of `letter`",
            &[
                "required condition: n <= 25",
                "this is false whenever the program gets here",
                "known here: 31 <= n; n <= 255",
            ][..],
        ),
        (
            "false of some of what's known",
            "",
            "\
fn letter(i: { i: u8 | i < 26 }) with {} { let _ = i; }
fn f(n: u8) with {} { if n > 20 { letter(n); } }
fn main() {}",
            "can't prove `i < 26` for argument `i` of `letter`",
            &[
                "required condition: n <= 25",
                "known here: 21 <= n; n <= 255",
            ][..],
        ),
        (
            "false for an operator",
            "",
            "\
fn f(n: u8) -> u8 with {} { let m = n; 7 / (m - n) }
fn main() {}",
            "`/` may panic, but `f` doesn't say `with panic`",
            &[
                "required condition: m != n",
                "this is false whenever the program gets here",
                "known here: m == n; 0 <= n; n <= 255; 0 <= m; m <= 255",
            ][..],
        ),
        (
            "never true",
            "",
            "\
fn absurd(u: { u: () | false }) with {} { let _ = u; }
fn f(n: u8) with {} { if n > 3 { absurd(()); } }
fn main() {}",
            "can't prove `false` for argument `u` of `absurd`",
            &[
                "required condition: false",
                "this is never true, so the program must never get here, and what's known doesn't show that it doesn't",
            ][..],
        ),
        (
            "a field that's written",
            "",
            "\
#[derive(Discard)]
struct Clock { hour: { h: u32 | h < 24 } }
impl Clock { fn tick(&mut self) with {} { self.hour = self.hour + 1; } }
fn main() {}",
            "can't prove `h < 24` for what's written through `self.hour`",
            &[
                "required condition: self.hour <= 22",
                "known here: self.hour <= 23; 0 <= self.hour",
            ][..],
        ),
        (
            "an element that's pushed",
            "",
            "\
use alloc::list::List;
fn f(l: &mut List<{ x: u8 | x < 9 }>, n: u8) with alloc { if n < 20 { l.push(n); } }
fn main() {}",
            "can't prove `x < 9` for argument `v` of `push`",
            &[
                "required condition: n <= 8",
                "known here: n <= 19; 0 <= n",
            ][..],
        ),
        (
            "what was known of the value before",
            "",
            "\
fn at(a: &[u8], i: { i: usize | i < a.len() }) with {} { let _ = (a, i); }
fn f(a: &[u8]) with {} {
    let mut i: usize = 0;
    while i < a.len() {
        i = i + 1;
        at(a, i);
    }
}
fn main() {}",
            "can't prove `i < a.len()` for argument `i` of `at`",
            &[
                "required condition: i < a.len()",
                "known here: 0 < i; i <= a.len(); 0 <= a.len(); a.len() <= core::num::greatest::<isize>(); i <= core::num::greatest::<usize>()",
                "assignment invalidated facts about the previous value of `i`",
            ][..],
        ),
        (
            "an invariant, by what the call gives",
            RING,
            "\
fn f(ring: &mut Ring) with alloc {
    let mut n: u32 = 1;
    if ring.len() == 0 {
        while n <= 10 invariant ring.len() == n - 1 {
            sure(ring.push(n));
            n = n + 1;
        }
    }
}
fn main() {}",
            "can't prove `b` for argument `ok` of `sure`",
            &[
                "required condition: the value is true",
                "known here: n <= 10; the value == (n <= 8); ring.items.len() == n || 9 <= n; 0 <= n; 0 <= ring.items.len(); ring.items.len() <= core::num::greatest::<isize>()",
                "mutable lending invalidated facts about the previous value of `*ring`",
                "assignment in this loop may change `n`",
                "facts from before this loop are not assumed for every iteration, only its `invariant`, which can say more of what stays true each time round",
            ][..],
        ),
        (
            "an invariant, of what's gone",
            RING,
            "\
fn f(ring: &mut Ring) with alloc {
    let mut n: u32 = 1;
    if ring.len() == 0 {
        while n <= 10 invariant ring.len() < n {
            sure(ring.push(n));
            n = n + 1;
        }
    }
}
fn main() {}",
            "can't prove `b` for argument `ok` of `sure`",
            &[
                "required condition: the value is true",
                "known here: n <= 10; 0 <= n; 0 <= ring.items.len(); ring.items.len() <= core::num::greatest::<isize>()",
                "mutable lending invalidated facts about the previous value of `*ring`: ring.items.len() < n",
                "assignment in this loop may change `n`",
                "facts from before this loop are not assumed for every iteration, only its `invariant`, which can say more of what stays true each time round",
            ][..],
        ),
        (
            "what an assignment lost",
            "",
            "\
fn get() -> u32 with {} { 3 }
fn small(n: { n: u32 | n < 9 }) with {} { let _ = n; }
fn f(mut a: u32) with {} { if a < 9 { a = get(); small(a); } }
fn main() {}",
            "can't prove `n < 9` for argument `n` of `small`",
            &[
                "required condition: a <= 8",
                "known here: 0 <= a; a <= 4294967295",
                "assignment invalidated facts about the previous value of `a`: a <= 8",
            ][..],
        ),
        (
            "what two changes lost, each its own",
            "",
            "\
fn get() -> u32 with {} { 3 }
fn less(b: u32, a: { a: u32 | a < b }) with {} { let _ = (a, b); }
fn f(mut a: u32, mut b: u32) with {} { if a < b { a = get(); b = get(); less(b, a); } }
fn main() {}",
            "can't prove `a < b` for argument `a` of `less`",
            &[
                "required condition: a < b",
                "known here: 0 <= a; a <= 4294967295; 0 <= b; b <= 4294967295",
                "assignment invalidated facts about the previous value of `b`",
                "assignment invalidated facts about the previous value of `a`: a < b",
            ][..],
        ),
        (
            "the greatest usize, and a field behind a reference",
            "",
            "\
#[derive(Discard)]
struct Grid { w: usize, h: usize }
fn f(g: &Grid) -> usize with {} { g.w + g.h }
fn main() {}",
            "`+` may panic, but `f` doesn't say `with panic`",
            &[
                "required condition: 0 <= g.w + g.h && g.w + g.h <= core::num::greatest::<usize>()",
                "known here: 0 <= g.w; g.w <= core::num::greatest::<usize>(); 0 <= g.h; g.h <= core::num::greatest::<usize>()",
            ][..],
        ),
        (
            "a reference alone",
            "",
            "\
fn f(r: &u8) -> { v: u8 | v < 9 } with {} { *r }
fn main() {}",
            "can't prove `v < 9` for the result of `f`",
            &[
                "required condition: *r <= 8",
                "known here: 0 <= *r; *r <= 255",
            ][..],
        ),
        (
            "what another package keeps to itself",
            "",
            "\
use alloc::list::List;
fn f(l: List<u8>) -> { v: usize | v < 9 } with {} { l.len() }
fn main() {}",
            "can't prove `v < 9` for the result of `f`",
            &[
                "required condition: l.len() <= 8",
                "known here: 0 <= l.len(); l.len() <= core::num::greatest::<isize>()",
            ][..],
        ),
        (
            "more is known than there's room for",
            "",
            "\
fn f(a: u8, b: u8, c: u8, d: u8, x: { x: u8 | a < b && b < c && c < d && d < x }) -> { v: u8 | v < 9 } with {} {
    if a > 1 { if b > 2 { if c > 3 { if d > 4 { if x < 200 { return x; } } } } }
    0
}
fn main() {}",
            "can't prove `v < 9` for the result of `f`",
            &[
                "required condition: x <= 8",
                "known here: a < b; b < c; c < d; d < x; x <= 199; 0 <= x",
            ][..],
        ),
        (
            "a loop's end",
            "",
            "\
fn f(n: u32) with {} { let mut i: u32 = 0; while i < n ends by n - i { if i == 3 { continue; } i += 1; } }
fn main() {}",
            "can't prove `n - i`, which the loop ends by, goes down each time round",
            &[
                "required condition: `n - i` is less than it was",
                "this is false whenever the program gets here",
                "it must be less than it was, and what it was at least 0; of several, the first that changes",
            ][..],
        ),
        (
            "a `for`'s variable, by what it goes over",
            "",
            "\
fn small(n: { n: u16 | n < 9 }) with {} { let _ = n; }
fn f(n: u16) with {} { for i in 1..n { small(i); } }
fn main() {}",
            "can't prove `n < 9` for argument `n` of `small`",
            &[
                "required condition: i <= 8",
                "known here: i < n; 0 < i; 0 <= n; n <= 65535; i <= 65535",
            ][..],
        ),
        (
            "a `for`'s variable, of an index",
            "",
            "\
fn f(s: &[u8]) with {} { for i in 0..s.len() { let _ = s[i + 1]; } }
fn main() {}",
            "can't prove `i < self.len()` for argument `i` of `index`",
            &[
                "required condition: i <= s.len() - 2",
                "known here: i < s.len(); 0 < s.len(); s.len() <= core::num::greatest::<isize>(); 0 <= i; i <= core::num::greatest::<usize>()",
            ][..],
        ),
        (
            "bounds that meet, and one looser than another",
            "",
            "\
fn small(n: { n: u8 | n < 9 }) with {} { let _ = n; }
fn f(n: u8, m: u8) with {} { if n < 50 { if n <= m { if n >= m { if n < 20 { small(n); } } } } }
fn main() {}",
            "can't prove `n < 9` for argument `n` of `small`",
            &[
                "required condition: n <= 8",
                "known here: n == m; n <= 19; 0 <= n; 0 <= m; m <= 255",
            ][..],
        ),
        (
            "of a value that has no name and may not be there",
            "",
            "\
fn small(o: Option<{ n: u8 | n < 9 }>) with {} { let _ = o; }
fn f(o: Option<u8>, x: { x: u8 | x > 20 }) with {} { small(o.map(|_n: u8| x)); }
fn main() {}",
            "can't prove `n < 9` for argument `o` of `small`",
            &[
                "required condition: n < 9",
                "known here: 21 <= x; x <= 255",
            ][..],
        ),
        (
            "false of a value that may be there",
            "",
            "\
fn one(o: (bool, Option<{ n: u8 | n < 9 }>)) with {} { let _ = o; }
fn f(o: Option<u8>, x: { x: u8 | x > 20 }) with {} { one((true, o.map(|_n: u8| x))); }
fn main() {}",
            "can't prove `n < 9` for argument `o` of `one`",
            &[
                "required condition: the value <= 8",
                "this is false of a value that may be there",
                "known here: 21 <= x; the value == x; x <= 255; 0 <= the value; the value <= 255",
            ][..],
        ),
        (
            "false of the value there",
            "",
            "\
use alloc::list::List;
fn f(l: &mut List<{ n: u8 | n < 9 }>) with alloc { l.push(99); }
fn main() {}",
            "can't prove `n < 9` for argument `v` of `push`",
            &[
                "required condition: n < 9",
                "this is false of a value that may be there: 99",
            ][..],
        ),
        (
            "one of two values",
            "",
            "\
fn small(n: { n: u8 | n < 9 }) with {} { let _ = n; }
fn f(c: bool) with {} { small(if c { 3 } else { 99 }); }
fn main() {}",
            "can't prove `n < 9` for argument `n` of `small`",
            &[
                "required condition: the value <= 8",
                "known here: 0 <= the value; the value <= 255",
            ][..],
        ),
        (
            "a loop's end, whose second value can't be said",
            "",
            "\
fn f(n: u64) with {} {
    let a: u32 = 5;
    let mut i = n;
    while i > 0 ends by a, i * 18446744073709551615 * 18446744073709551615 { i -= 1; }
}
fn main() {}",
            "can't prove `a, i * 18446744073709551615 * 18446744073709551615`, which the loop ends by, goes down each time round",
            &[
                "required condition: `a, i * 18446744073709551615 * 18446744073709551615` is less than it was",
                "it must be less than it was, and what it was at least 0; of several, the first that changes",
            ][..],
        ),
    ] {
        let (error, rendered) = rejected(&format!("{before}{src}"));
        assert_eq!(error.message, message, "{what}:\n{rendered}");
        let may_be_true = "this does not show that it is false";
        let (maybe, said): (Vec<&str>, Vec<&str>) =
            (error.notes.iter().map(|(_, n)| n.as_str())).partition(|n| n.contains(may_be_true));
        assert_eq!(said, notes, "{what}:\n{rendered}");
        let isnt = |n: &&str| n.starts_with("this is false") || n.starts_with("this is never true");
        assert_eq!(maybe.is_empty(), said.iter().any(isnt), "{what}:\n{rendered}");
    }
}
