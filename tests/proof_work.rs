//! How much work checking refinements takes, counted, not timed
//! (`t_lang::check::work`): runs of Fourier–Motzkin, cases split, and the
//! size of the carried refinements said of values. Each program here once
//! took time exponential in its size (docs/61-proof-search.md); each test
//! bounds the work of one size, and checks that it grows slowly with the
//! size. The counts depend only on the program, so the bounds hold on any
//! machine. `PRINT_WORK=1` prints them.

use std::path::Path;
use t_lang::check::{Work, work};

/// The work checking `src` takes, which must check: of the program alone,
/// the libraries being checked first, and checked as `t check` does, as
/// lowering it would check the libraries' bodies it reaches.
fn work_of(src: &str) -> Work {
    let check = |src| t_lang::check_only_files(Path::new("main.t"), src, &t_lang::no_files);
    let _ = check("fn main() {}");
    let before = work();
    let checked = check(src);
    if let Err(e) = &checked.result {
        panic!("{}\n{src}", e.render_in(&checked.sources));
    }
    let after = work();
    let w = Work {
        refutations: after.refutations - before.refutations,
        cases: after.cases - before.cases,
        carried: after.carried - before.carried,
    };
    if std::env::var_os("PRINT_WORK").is_some() {
        eprintln!("{w:?}");
    }
    w
}

/// That the work at each size is under `limit`, and the largest size's
/// is at most `growth` times the smallest's.
fn bounded(sizes: &[usize], program: impl Fn(usize) -> String, limit: Work, growth: u64) {
    let ws: Vec<Work> = sizes.iter().map(|&k| work_of(&program(k))).collect();
    for (k, w) in sizes.iter().zip(&ws) {
        assert!(
            w.refutations <= limit.refutations
                && w.cases <= limit.cases
                && w.carried <= limit.carried,
            "size {k}: {w:?}, over {limit:?}"
        );
    }
    let (first, last) = (ws[0], ws[ws.len() - 1]);
    let grows = |a: u64, b: u64| b <= growth * a.max(1);
    assert!(
        grows(first.refutations, last.refutations)
            && grows(first.cases, last.cases)
            && grows(first.carried, last.carried),
        "from {first:?} to {last:?}: more than {growth} times"
    );
}

/// t-maze's search, first written as one method: a struct with `k` fields
/// refined by a product, a loop that passes `Some(&found)` and can
/// `break`, and a store after. Each field made it about 4 times slower:
/// 5, 21 and 94 seconds for 1, 2 and 3 with 0.76.0.
fn fields(k: usize) -> String {
    let decls: String = (0..k)
        .map(|i| {
            format!("    g{i}: {{ g: Graph | g.count() == board.width() * board.height() }},\n")
        })
        .collect();
    let inits: String = (0..k)
        .map(|i| format!("g{i}: Graph {{ n: 4 }}, "))
        .collect();
    format!(
        "use alloc::list::List;

#[derive(Discard)]
struct Board {{ w: usize, h: usize }}

impl Board {{
    #[measure]
    fn width(&self) -> usize {{ self.w }}
    #[measure]
    fn height(&self) -> usize {{ self.h }}
}}

#[derive(Discard)]
struct Graph {{ n: usize }}

impl Graph {{
    #[measure]
    fn count(&self) -> usize {{ self.n }}
}}

#[derive(Discard)]
struct Found {{ squares: usize, far: {{ f: List<Option<u64>> | f.len() == squares }} }}

#[derive(Discard)]
struct Game {{
    board: Board,
{decls}    you: {{ v: usize | v < board.width() * board.height() }},
    steps: u64,
    found: Option<{{ f: Found | f.squares == board.width() * board.height() }}>,
}}

fn look(
    b: &Board,
    f: Option<&{{ f: Found | f.squares == b.width() * b.height() }}>,
    upto: u64,
) -> {{ l: List<u8> | l.len() == b.width() * b.height() }} with {{alloc, panic}} {{
    let n = b.width() * b.height();
    let mut l = List::filled(n, 0u8);
    let Some(f) = f else {{ return l }};
    for v in 0..n invariant l.len() == n && n == f.squares {{
        if let Some(d) = f.far[v] {{
            if d <= upto {{
                l.set(v, 1);
            }}
        }}
    }}
    l
}}

fn ready(k: u64) -> Result<bool, u8> {{ if k == 99 {{ Err(1) }} else {{ Ok(k % 7 == 3) }} }}

impl Game {{
    fn run(
        &mut self,
        found: {{ f: Found | f.squares == self.board.width() * self.board.height() }},
    ) -> Result<bool, u8> with {{alloc, panic}} {{
        let top = found.far[self.you].unwrap_or(0);
        let mut k: u64 = 1;
        let mut go_on = true;
        while k <= 60 {{
            let upto = match core::num::checked_mul(top, k) {{
                Some(t) => t / 60,
                None => top,
            }};
            let lit = look(&self.board, Some(&found), upto);
            let _ = lit.len();
            if ready(k)? {{
                go_on = false;
                break;
            }}
            k = k + 1;
        }}
        self.found = Some(found);
        Ok(go_on)
    }}
}}

fn main() with {{alloc, panic}} {{
    let mut g = Game {{ board: Board {{ w: 2, h: 2 }}, {inits}you: 0, steps: 0, found: None }};
    let _ = g.run(Found {{ squares: 4, far: List::filled(4, None) }});
}}
"
    )
}

#[test]
fn refined_fields_across_a_breaking_loop() {
    let limit = Work {
        refutations: 800,
        cases: 100,
        carried: 200,
    };
    bounded(&[1, 3, 5], fields, limit, 3);
}

/// t-maze's walls, an enum of refined pairs in a list, with `k` more
/// facts about the sizes in scope. One took 512 cases and failed, or two
/// minutes with the facts.
fn walls(k: usize) -> String {
    let more: String = (0..k)
        .map(|i| format!(", m{i}: {{ m: usize | m == width + {i} }}"))
        .collect();
    format!(
        "use alloc::list::List;

#[derive(Copy, Discard)]
enum Wall<E, S> {{ East(E), South(S) }}

fn need(n: usize, x: {{ x: usize | x < n }}) -> usize {{ x }}

fn walls(
    width: {{ w: usize | w > 0 }},
    height: {{ h: usize | h > 0 }},
    n: {{ n: usize | n == width * height }}{more},
) -> usize with alloc {{
    let mut walls: List<
        Wall<
            ({{ x: usize | x + 1 < width }}, {{ y: usize | y < height }}),
            ({{ x: usize | x < width }}, {{ y: usize | y + 1 < height }}),
        >,
    > = List::new();
    for y in 0..height {{
        for x in 0..width {{
            if x + 1 < width {{
                walls.push(Wall::East((x, y)));
            }}
            if y + 1 < height {{
                walls.push(Wall::South((x, y)));
            }}
        }}
    }}
    let mut s: usize = 0;
    for wall in walls.iter() {{
        match *wall {{
            Wall::East((x, y)) => {{
                let _ = need(width, x + 1);
                let _ = need(n, y * width + x);
            }},
            Wall::South((x, y)) => {{
                let _ = need(height, y + 1);
                let _ = need(n, y * width + x);
            }},
        }}
        s = core::num::wrapping_add(s, 1);
    }}
    s
}}

fn main() {{}}
"
    )
}

#[test]
fn an_enum_of_refined_pairs() {
    // 4000 until step 90, whose `push` ensures its capacity doesn't
    // shrink: a fact more at each push, about 3% more work, the same at
    // each size.
    let limit = Work {
        refutations: 4200,
        cases: 400,
        carried: 1000,
    };
    bounded(&[0, 2, 4], walls, limit, 3);
}

/// t-maze's game loop: `k` lines written with f-strings in a loop, of a
/// struct whose fields are refined, each a value made of nested
/// combinators, each of which the carried refinements of what's in it
/// were copied into, again at each call, which grew without end.
fn lines(k: usize) -> String {
    let puts: String = (0..k)
        .map(|i| {
            format!(
                "            line.put(&f\"{i}: steps {{self.steps}}, time {{self.time}}, at {{self.you}}.\").unwrap();\n"
            )
        })
        .collect();
    format!(
        "use alloc::list::List;
use alloc::string::String;
use core::fmt::Write;

#[derive(Discard)]
struct Game {{
    n: usize,
    cells: {{ c: List<u8> | c.len() == n }},
    you: {{ v: usize | v < n }},
    steps: u64,
    time: u64,
    found: Option<{{ f: List<{{ v: usize | v < n }}> | f.len() <= n }}>,
}}

impl Game {{
    fn play(&mut self, keys: &List<u8>) -> usize with alloc {{
        let mut out: usize = 0;
        for key in keys.iter() {{
            let mut line = String::new();
{puts}            if let Some(f) = &self.found {{
                line.put(&f\"  found {{f.len()}}\").unwrap();
            }}
            out = core::num::wrapping_add(out, line.as_str().len());
            if *key == 1 {{
                self.steps = core::num::wrapping_add(self.steps, 1);
                self.found = None;
            }} else if *key == 2 {{
                self.time = core::num::wrapping_add(self.time, 1);
            }}
        }}
        out
    }}
}}

fn main() {{}}
"
    )
}

#[test]
fn lines_written_in_a_loop() {
    // What's learned of a value after it's made carries the fact it's said
    // under (step 99), a case more in each: 2870 carried at 5 before.
    let limit = Work {
        refutations: 100,
        cases: 50,
        carried: 6000,
    };
    bounded(&[1, 3, 5], lines, limit, 6);
}

/// t-chess's `apply`: `k` statements `if from == c || to == c { .. }`, a
/// branch that lends `g` to a call, and then `to + 16`, which `to <= 63`
/// alone proves. With 0.77.0, three of them took 512 cases and failed:
/// the facts' disjunctions were split before the goal's, and backjumping
/// counted splits an equation had been substituted from as needed.
fn corners(k: usize) -> String {
    let fields: String = (0..k).map(|i| format!("c{i}: bool, ")).collect();
    let inits: String = (0..k).map(|i| format!("c{i}: true, ")).collect();
    let ifs: String = (0..k)
        .map(|i| {
            let c = [7, 56, 63, 0, 9, 54, 15, 48][i % 8];
            format!("    if from == {c} || to == {c} {{\n        g.c{i} = false;\n    }}\n")
        })
        .collect();
    format!(
        "#[derive(Discard)]
struct Game {{ {fields}n: u8, ep: Option<u8> }}

fn put(g: &mut Game, s: {{ s: u8 | s < 64 }}) {{ g.n = s }}

fn apply(g: &mut Game, from: {{ s: u8 | s < 64 }}, to: {{ s: u8 | s < 64 }}, pawn: bool) with {{}} {{
{ifs}    if from == 4 || from == 60 {{
        if to == from + 2 {{
            put(g, from + 3);
        }} else if to + 2 == from {{
            g.n = from - 4;
        }}
    }}
    g.ep = if pawn && (to == from + 16 || from == to + 16) {{ Some((from + to) / 2) }} else {{ None }};
}}

fn main() {{
    let mut g = Game {{ {inits}n: 0, ep: None }};
    apply(&mut g, 12, 28, true);
}}
"
    )
}

#[test]
fn disjunctions_the_goal_doesnt_need() {
    let limit = Work {
        refutations: 400,
        cases: 60,
        carried: 100,
    };
    bounded(&[1, 3, 5, 7], corners, limit, 3);
}

/// t-fmt's `spec_of`, of `t fmt` written in T: `k` nested `if let`s,
/// each level setting an `Option` of a pair, read and added to after.
/// With 0.107.1 a join copied everything known in each branch into the
/// condition of each case it joined, and what was said of the `Option`
/// was read again at each object in it: 28 seconds for the lexer's, over
/// two minutes for 5. Docs/61's lemmas J1 and J2.
fn nested(k: usize) -> String {
    let mut body = String::new();
    let mut ind = String::from("    ");
    for i in 0..k {
        body += &format!("{ind}if let Some(r{i}) = s.strip_prefix('a') {{\n");
        ind += "    ";
        body += &format!("{ind}if r{i}.len() > {i} {{\n");
        body += &format!("{ind}    pad = Some((r{i}.chars().next(), r{i}.len()));\n");
        body += &format!("{ind}}}\n");
    }
    for _ in 0..k {
        ind.truncate(ind.len() - 4);
        body += &format!("{ind}}}\n");
    }
    format!(
        "fn f(s: &str, n: usize) -> Option<usize> {{
    let mut pad: Option<(Option<char>, usize)> = None;
{body}    let Some((c, m)) = pad else {{ return None }};
    let _ = c;
    if m < 100 && n < 100 {{ Some(m + n + 1) }} else {{ None }}
}}

fn main() {{
    let _ = f(\"abc\", 1);
}}
"
    )
}

#[test]
fn nested_branches_joined() {
    let limit = Work {
        refutations: 100,
        cases: 20,
        carried: 20_000,
    };
    bounded(&[3, 5, 7], nested, limit, 10);
}

/// A body that calls a function with a conditional effect `k` times, each
/// time on a value nothing's known of, so that each call's proof that the
/// effect can't happen fails, and is asked again of the facts its goal
/// doesn't mention, in case they can't all hold (lemma P3 of
/// docs/81-contradictions-and-fn-types.md). Those are the same at each
/// call: what a `match` gave `m`, of which three arms can't be, the
/// return before it says. t-fmt's parser spent most of its check on them,
/// asked again of the same facts at each call (step 122).
fn probes(k: usize) -> String {
    let params: String = (0..k).map(|i| format!(", x{i}: u8")).collect();
    let calls: String = (0..k).map(|i| format!("    let _ = g(x{i});\n")).collect();
    format!(
        "fn g(x: u8) -> u8 with panic if x == 0 {{
    if x == 0 {{
        panic(\"zero\");
    }}
    x
}}

fn f(a: u8, b: u8, c: u8, k: u8{params}) -> u8 {{
    let m = match k {{
        0 => a,
        1 => b,
        2 => c,
        _ => a / 2,
    }};
    if k < 3 {{
        return 0;
    }}
{calls}    m
}}

fn main() {{}}
"
    )
}

// Asked again at each call, 123 and 483 refutations; once, 24 and 54.
#[test]
fn failed_proofs_ask_of_the_same_facts_once() {
    let limit = Work {
        refutations: 120,
        cases: 100,
        carried: 100,
    };
    bounded(&[10, 40], probes, limit, 3);
}

/// A loop over `(0..m).enumerate()` and `k` sums of a product of its
/// index that can overflow, in a function whose effects are inferred: each
/// proof that one can't fails, as it can, and a proof that fails looks at
/// every case until one can hold. The range's `most()` is a choice between
/// two values (`Walk::choose`), said as two disjunctions until
/// retrospective 28, which split into three cases that can hold where one
/// disjunction of two cases says the same. With an inner loop over
/// `(0..r).enumerate()`, 0.136.0 took 23 seconds to check one sum, and
/// 0.131.0, which knew less of ranges, 0.2.
fn enumerated(k: usize) -> String {
    let sums: String = (0..k)
        .map(|j| format!("        acc = acc + (q * n + i + {j}) as u64;\n"))
        .collect();
    format!(
        "fn f(n: usize, m: usize) -> u64 {{
    let mut acc: u64 = 0;
    for (q, i) in (0..m).enumerate() {{
{sums}    }}
    acc
}}

fn main() {{}}
"
    )
}

// Two disjunctions a choice: 21,201 refutations and 645 cases for one sum;
// one, 6,895 and 291; and a lemma said with the splits it follows from,
// not all of its case's (0.136.2), 1,364 and 150; with one-way guesses
// (0.138.0), 1,557 and 162; and with those that fall the first time round
// found by the first walk (0.138.2), 1,460 and 156.
#[test]
fn failed_proofs_past_a_ranges_most() {
    let limit = Work {
        refutations: 2_000,
        cases: 250,
        carried: 100,
    };
    bounded(&[1], enumerated, limit, 1);
}

/// Loops over ranges, the inner `depth` of them enumerated, and a sum of a
/// product of an index that can overflow, in a function whose effects are
/// inferred. Most cases of each failed proof are refuted only with a
/// lemma about the product, which until 0.136.2 said it depended on every
/// split above its case, so nothing was skipped: the search went back
/// split by split, and every proof here reached the limit of 512 cases.
/// With two enumerated loops, 0.136.1 took 72 seconds to check it.
fn enumerated_within(depth: usize) -> String {
    let mut loops = String::new();
    let mut close = String::new();
    let (mut bound, mut indent) = ("r".to_string(), "        ".to_string());
    for d in 0..depth {
        loops += &format!("{indent}for (q{d}, i{d}) in (0..{bound}).enumerate() {{\n");
        close = format!("{indent}}}\n") + &close;
        bound = format!("i{d}");
        indent += "    ";
    }
    format!(
        "fn f(n: usize, m: usize) -> u64 {{
    let mut acc: u64 = 0;
    for r in 0..m {{
{loops}{indent}acc = acc + (q0 * n + {bound}) as u64;
{close}    }}
    acc
}}

fn main() {{}}
"
    )
}

// 1,562 refutations and 176 cases for one enumerated loop, 2,320 and 246
// for two; with one-way guesses (0.138.0), each of which the first walk's
// failed proofs ask of what's at both ends of a fact, a walk more, 2,361
// and 245, and 3,662 and 348; with those that fall the first time round
// found by the first walk (0.138.2), 1,730 and 186, and 2,673 and 268.
// With `acc` guessed one way in the same walk (0.139.1), 1,385 and 169, and
// 2,789 and 380, and 48 and 160 carried where 48 and 96 were: that it only
// goes down holds the first time round at the outer loops, where the first
// walk's trial pins it at the inner, and falls a loop a walk, four walks
// where two were ("What it doesn't do" in docs/130-one-way.md); each walk
// doesn't try the sum again, and it checks in less time than on 0.139.0.
#[test]
fn failed_proofs_past_two_enumerated_ranges() {
    let limit = Work {
        refutations: 3_000,
        cases: 400,
        carried: 200,
    };
    bounded(&[1, 2], enumerated_within, limit, 4);
}

/// Loops whose proofs fail, as they take from what nothing bounds: each is
/// walked once with guesses, of only what its failed proof could use
/// (docs/130-one-way.md). Not a range's fields, which are private to
/// core, so nothing here could say they only go one way; nor that a count
/// that goes up only goes down, which its proof would use, nor one that
/// goes down that it only goes up.
fn failing_loops(k: usize) -> String {
    let mut src = String::new();
    for j in 0..k {
        src += &format!(
            "fn over{j}(n: usize, m: usize) -> usize {{
    let mut s: usize = 0;
    for i in 0..n {{
        s = m - i;
    }}
    s
}}

fn up{j}(a: &[u8], m: usize) -> usize {{
    let mut v: usize = 0;
    let mut s: usize = 0;
    for _x in a {{
        v = v + 1;
        s = m - v;
    }}
    s
}}

fn down{j}(a: &[u8], m: usize) -> usize {{
    let mut v: usize = 100;
    let mut s: usize = 0;
    for _x in a {{
        if v > 0 {{
            v = v - 1;
        }}
        s = v - m;
    }}
    s
}}

"
        );
    }
    src + "fn main() {}\n"
}

// Two of each: 1,248 refutations and 320 cases; 322 since the first walk
// reads at each loop's head what a guess could be of (0.138.2). Guessing a
// range's fields, 1,278 and 334; a count that went up, by the step test,
// where it didn't, 1,340 and 342; down, 1,318 and 342. So the bound is
// close.
#[test]
fn failed_proofs_guess_only_what_they_take() {
    let w = work_of(&failing_loops(2));
    assert!(w.refutations <= 1_265 && w.cases <= 326, "{w:?}");
}

/// Loops whose proofs fail, as they take a bound of what the loop changes
/// that no one-way guess can give: `sum`'s `s + i` takes upper bounds of
/// `s` and `i`, which only go up, so each guess that it only goes down
/// falls the first time round; and `leading`'s `c.lines + 1` takes one of
/// `c.lines`, which nothing knew of as the loop started, nor of `c.next`,
/// so nothing's guessed of either, as t-fmt's `Trivia::leading`. Their
/// first walk finds there's nothing to guess, and they're walked once
/// (docs/130-one-way.md, "Which guesses fall the first time round").
/// `halve`'s `r` is guessed to only go up, which holds, and only down,
/// which falls: one walk with the one, not two; and so are `chained`'s
/// `r` and `t` at its second loop, where what `r` starts as is said only
/// by the guess of it at its first.
fn guesses_that_fall(k: usize) -> String {
    let mut src = String::new();
    for j in 0..k {
        src += &format!(
            "fn sum{j}(a: &[u8]) -> usize {{
    let mut i: usize = 0;
    let mut s: usize = 0;
    while i < a.len() {{
        s = s + i;
        i = i + 1;
    }}
    s
}}

#[derive(Discard)]
struct Comments{j} {{
    next: usize,
    lines: usize,
}}

fn leading{j}(c: &mut Comments{j}, a: &[u8]) {{
    while c.next < a.len() {{
        c.lines = c.lines + 1;
        c.next = c.next + 1;
    }}
}}

fn halve{j}(n: u32, k: u32) -> u32 with {{}} {{
    let mut r: u32 = 1;
    let mut i: u32 = 0;
    while i < k {{
        if r < 1000 {{
            r = r * 2;
        }}
        i = i + 1;
    }}
    n / r
}}

fn chained{j}(n: i32, k: u32) -> i32 with {{}} {{
    let mut r: i32 = 1;
    let mut i: u32 = 0;
    while i < k {{
        if r < 1000 {{
            r = r * 2;
        }}
        i = i + 1;
    }}
    let mut t: i32 = 1;
    let mut j: u32 = 0;
    while j < k {{
        if t < 1000 && r < 1000 {{
            t = t + r;
        }}
        if r < 1000 {{
            r = r * 2;
        }}
        j = j + 1;
    }}
    n / t
}}

"
        );
    }
    src + "fn main() {}\n"
}

// Two of each: 368 refutations and 200 cases; 412 and 248 with 0.138.1,
// which walked each again. They were 322 and 180 until 0.147.2, which asks
// of an operator that fails in a function that can't panic whether it's
// false that it's safe, to say so.
#[test]
fn guesses_that_fall_first_time_round_take_no_walk() {
    let w = work_of(&guesses_that_fall(2));
    assert!(w.refutations <= 380 && w.cases <= 205, "{w:?}");
}

/// `k` sums in a loop, none of which can be proved not to overflow, in a
/// function that says it may panic: its walks with guesses each fail them.
fn sums(k: usize) -> String {
    let lines: String = (0..k)
        .map(|j| format!("        acc = acc + (n * i + {j}) as u64;\n"))
        .collect();
    format!(
        "fn sums(n: usize, m: usize) -> u64 with panic {{
    let mut acc: u64 = 0;
    for i in 1..m {{
{lines}    }}
    acc
}}

fn main() {{
    let _ = sums(3, 4);
}}
"
    )
}

// 1101 refutations and 123 cases; 1509 and 153 when each walk tried again
// what the one before it failed (docs/130-one-way.md, "What a walk after
// another doesn't try").
#[test]
fn what_failed_in_a_walk_before_is_not_tried_again() {
    let w = work_of(&sums(4));
    assert!(w.refutations <= 1150 && w.cases <= 130, "{w:?}");
}
