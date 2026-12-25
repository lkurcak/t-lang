//! Threads that wait for each other (docs/141-waiting.md), each program run
//! many times, its threads in another order each time
//! (`interp::run_shuffled`): in the interpreter, where one step of a thread's
//! is an atomic operation, a sleep or a wake, and which thread takes the next
//! is drawn at random. A wake that's missed leaves a thread asleep that
//! nobody will wake, which the interpreter finds: a deadlock.
//!
//! The honest programs are of core's own `Mutex`, `Barrier` and `Condvar`,
//! and of a program's own waiting on an `Atomic<u32>`. The lying ones each
//! have one of the known ways to get it wrong, which some order must show:
//! they say that what the honest ones pass is a test.

use std::sync::Arc;
use t_lang::interp;

/// What running `src` gives, in the order `seed` says: what it wrote, or
/// the message of the error that stopped it.
fn runs(exe: &t_lang::mono::Executable, seed: u64) -> Result<String, String> {
    let mut term = interp::Captured::default();
    match interp::run_shuffled(exe, "main", &mut term, seed).result {
        Ok(_) => Ok(String::from_utf8(term.out).unwrap()),
        Err(e) => Err(e.message),
    }
}

/// How each of `seeds` orders of `src` ended, but for those that ended as
/// they should, writing `want`.
fn wrong(name: &str, src: &str, want: &str, seeds: u64) -> Vec<(u64, Result<String, String>)> {
    let checked = t_lang::check_source(src);
    let program = checked.result.unwrap_or_else(|e| {
        panic!("{name}: {}\n{src}", e.render_in(&checked.sources));
    });
    let exe = Arc::new(program.lower());
    let threads = 8;
    let of = |t: u64| {
        let (exe, want) = (exe.clone(), want.to_string());
        std::thread::Builder::new()
            // The programs' first thread runs on this one: they're small.
            .stack_size(64 << 20)
            .spawn(move || -> Vec<_> {
                (t..seeds)
                    .step_by(threads)
                    .map(|seed| (seed, runs(&exe, seed)))
                    .filter(|(_, r)| r.as_ref() != Ok(&want))
                    .collect()
            })
            .unwrap()
    };
    let running: Vec<_> = (0..threads as u64).map(of).collect();
    let mut found: Vec<_> = (running.into_iter())
        .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
        .collect();
    found.sort_by_key(|(seed, _)| *seed);
    found
}

/// How many orders each is run in: of the lying ones, the hardest to catch
/// went wrong in 7 of 100.
const SEEDS: u64 = 400;

/// Every order of `src` ends, and writes `want`.
fn honest(name: &str, src: &str, want: &str) {
    let found = wrong(name, src, want, SEEDS);
    assert!(
        found.is_empty(),
        "{name}: {} of {SEEDS} orders went wrong, the first {:?}\n{src}",
        found.len(),
        found[0]
    );
}

/// Some order of `src` ends as `why` says, by an error with that message
/// or with that written.
fn lying(name: &str, src: &str, want: &str, why: &str) {
    let found = wrong(name, src, want, SEEDS);
    let shown = |r: &Result<String, String>| match r {
        Ok(s) | Err(s) => s.contains(why),
    };
    assert!(
        found.iter().any(|(_, r)| shown(r)),
        "{name}: none of {SEEDS} orders says {why:?}; {} went wrong: {:?}\n{src}",
        found.len(),
        found.first()
    );
}

/// A lock on an `Atomic<u32>`, 0 while it's free: as `Mutex`'s, but in the
/// program's own words, `take` and `give` being what it does.
fn lock(take: &str, give: &str) -> String {
    format!(
        "use core::num::wrapping_add;
use core::sync::Atomic;

/// `state` is 0 while no thread has it, 1 while one has, and 2 while others
/// may sleep; `held` is how many have it, and `most` the most that ever did.
#[derive(Discard, Send, Sync)]
struct Lock {{ state: Atomic<u32>, held: Atomic<u32>, twice: Atomic<bool>, sum: Atomic<u32> }}

impl Lock {{
    fn turn(&self) {{
        {take}
        if self.held.fetch_add(1) != 0 {{ self.twice.store(true); }}
        self.sum.store(wrapping_add(self.sum.load(), 1));
        let _ = self.held.fetch_sub(1);
        {give}
    }}

    fn turns(&self) {{ for _ in 0..3u8 {{ self.turn(); }} }}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let l = Lock {{
        state: Atomic::new(0),
        held: Atomic::new(0),
        twice: Atomic::new(false),
        sum: Atomic::new(0),
    }};
    let a = os.threads.spawn(|| l.turns());
    let b = os.threads.spawn(|| l.turns());
    l.turns();
    a.join();
    b.join();
    let mut out = os.stdout;
    out.line(&f\"{{l.sum.load()}} {{l.twice.load()}}\")
}}
"
    )
}

/// What a lock on an atomic does to be taken, as `Mutex` does it, and given
/// back.
const TAKE: &str = "if self.state.compare_swap(0, 1) != 0 {
            while self.state.swap(2) != 0 { let _ = self.state.wait(2); }
        }";
const GIVE: &str = "if self.state.swap(0) == 2 { self.state.wake_one(); }";

#[test]
fn locks() {
    let want = "9 false\n";
    honest("as core's", &lock(TAKE, GIVE), want);
    let one = TAKE
        .replace("swap(2)", "swap(1)")
        .replace("wait(2)", "wait(1)");
    let always = "self.state.store(0); self.state.wake_one();";
    honest("a wake each time", &lock(&one, always), want);
    lying(
        "one that sleeps isn't said",
        &lock(&one, GIVE),
        want,
        "deadlock",
    );
    lying(
        "the wake before the change",
        &lock(
            TAKE,
            "if self.state.load() == 2 { self.state.wake_one(); } self.state.store(0);",
        ),
        want,
        "deadlock",
    );
    lying(
        "a look, then a change",
        &lock(
            "loop {
            if self.state.load() == 0 { self.state.store(2); break; }
            let _ = self.state.wait(2);
        }",
            GIVE,
        ),
        want,
        "true",
    );
    // One woken by the thread that gives it back may find it taken again,
    // by one that says 1: whoever else sleeps is forgotten.
    lying(
        "taken as if none slept",
        &lock(
            "while self.state.compare_swap(0, 1) != 0 {
            if self.state.compare_swap(1, 2) != 0 { let _ = self.state.wait(2); }
        }",
            GIVE,
        ),
        want,
        "deadlock",
    );
}

/// `Mutex`: three threads take turns, and none sees another's half done.
#[test]
fn mutex() {
    honest(
        "a mutex",
        "use core::num::wrapping_add;
use core::sync::{Atomic, Mutex};

#[derive(Discard, Send, Sync)]
struct Shared { sums: Mutex<(u32, u32)>, held: Atomic<u32>, wrong: Atomic<u32> }

fn work(s: &Shared) {
    for i in 0..3u32 {
        let before = s.sums.lock(|x| {
            if s.held.fetch_add(1) != 0 || x.0 != x.1 { let _ = s.wrong.fetch_add(1); }
            x.0 = wrapping_add(x.0, i);
            let _ = s.held.load();
            x.1 = wrapping_add(x.1, i);
            let _ = s.held.fetch_sub(1);
            x.0
        });
        if before < i { let _ = s.wrong.fetch_add(1); }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let s = Shared { sums: Mutex::new((0, 0)), held: Atomic::new(0), wrong: Atomic::new(0) };
    let a = os.threads.spawn(|| work(&s));
    let b = os.threads.spawn(|| work(&s));
    work(&s);
    a.join();
    b.join();
    let mut out = os.stdout;
    let wrong = s.wrong.load();
    out.line(&f\"{s.sums.into_inner():?} {wrong}\")
}
",
        "(9, 9) 0\n",
    );
}

/// A program of three threads that meet at `$barrier`, three rounds, two
/// meetings each: `wait` is what each calls there.
fn meeting(decls: &str, new: &str) -> String {
    format!(
        "use core::num::wrapping_mul;
use core::sync::Atomic;
{decls}
#[derive(Discard, Send, Sync)]
struct Shared {{ meet: Meet, added: Atomic<u32>, wrong: Atomic<u32>, last: Atomic<u32> }}

fn work(s: &Shared) {{
    for round in 1..=3u32 {{
        let _ = s.added.fetch_add(1);
        if s.meet.wait() {{ let _ = s.last.fetch_add(1); }}
        if s.added.load() != wrapping_mul(round, 3) {{ let _ = s.wrong.fetch_add(1); }}
        if s.meet.wait() {{ let _ = s.last.fetch_add(1); }}
    }}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let s = Shared {{
        meet: {new},
        added: Atomic::new(0),
        wrong: Atomic::new(0),
        last: Atomic::new(0),
    }};
    let a = os.threads.spawn(|| work(&s));
    let b = os.threads.spawn(|| work(&s));
    work(&s);
    a.join();
    b.join();
    let mut out = os.stdout;
    out.line(&f\"{{s.added.load()}} {{s.wrong.load()}} {{s.last.load()}}\")
}}
"
    )
}

#[test]
fn barriers() {
    let want = "9 0 6\n";
    honest(
        "core's barrier",
        &meeting(
            "use core::sync::Barrier;\ntype Meet = Barrier;\n",
            "Barrier::new(3)",
        ),
        want,
    );
    let own = |last: &str| {
        meeting(
            &format!(
                "
#[derive(Discard, Send, Sync)]
struct Meet {{ here: Atomic<u32>, round: Atomic<u32> }}

impl Meet {{
    fn wait(&self) -> bool {{
        let round = self.round.load();
        if self.here.fetch_add(1) == 2 {{
            {last}
            true
        }} else {{
            let _ = self.round.wait(round);
            false
        }}
    }}
}}
"
            ),
            "Meet { here: Atomic::new(0), round: Atomic::new(0) }",
        )
    };
    let next = "let _ = self.round.fetch_add(1);";
    let honestly = format!("self.here.store(0); {next} self.round.wake_all();");
    honest("a barrier of its own", &own(&honestly), want);
    lying(
        "one woken, of two",
        &own(&honestly.replace("wake_all", "wake_one")),
        want,
        "deadlock",
    );
    lying(
        "woken before the round changes",
        &own(&format!(
            "self.here.store(0); self.round.wake_all(); {next}"
        )),
        want,
        "deadlock",
    );
    lying(
        "the round changes before the count is 0",
        &own(&format!(
            "{next} self.round.wake_all(); self.here.store(0);"
        )),
        want,
        "deadlock",
    );
}

/// Two threads put three jobs each in a queue, which two others take them
/// from until there are no more: `$more` is where those wait.
fn queue(decls: &str, new: &str, wait: &str, give: &str, end: &str) -> String {
    format!(
        "use alloc::deque::Deque;
use core::num::wrapping_add;
use core::sync::{{Atomic, Condvar, Mutex}};
{decls}
#[derive(Discard, Send)]
struct Jobs {{ left: Deque<u32>, over: bool }}

#[derive(Discard, Sync)]
struct Shared {{ jobs: Mutex<Jobs>, more: More }}

fn next(s: &Shared) -> Option<u32> {{
    {wait}
}}

fn look(q: &mut Jobs) -> Option<Option<u32>> {{
    match q.left.pop_front() {{
        None if !q.over => None,
        job => Some(job),
    }}
}}

fn take(s: &Shared) -> u32 {{
    let mut sum = 0u32;
    while let Some(n) = next(s) {{ sum = wrapping_add(sum, n); }}
    sum
}}

fn give(s: &Shared, from: u32) with alloc {{
    for i in 0..3u32 {{
        let job = wrapping_add(from, i);
        {give}
    }}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let s = Shared {{ jobs: Mutex::new(Jobs {{ left: Deque::new(), over: false }}), more: {new} }};
    let a = os.threads.spawn(|| take(&s));
    let b = os.threads.spawn(|| take(&s));
    let c = os.threads.spawn(|| give(&s, 10));
    give(&s, 20);
    c.join();
    s.jobs.lock(|q| q.over = true);
    {end}
    let sum = wrapping_add(a.join(), b.join());
    let mut out = os.stdout;
    out.line(&sum)
}}
"
    )
}

#[test]
fn condvars() {
    let want = "96\n";
    let wait = "s.more.wait(&s.jobs, look)";
    let push = "s.jobs.lock(|q| q.left.push_back(job));";
    let give = format!("{push} s.more.wake_one();");
    let alias = "\ntype More = Condvar;\n";
    let core = |wait: &str, give: &str, end: &str| queue(alias, "Condvar::new()", wait, give, end);
    let end = "s.more.wake_all();";
    honest("a queue", &core(wait, &give, end), want);
    honest(
        "all woken for each job",
        &core(wait, &give.replace("wake_one", "wake_all"), end),
        want,
    );
    // Whatever wakes them, once the queue's over they find it so: only the
    // last wake can be missed.
    let over = "s.jobs.lock(|q| q.over = true);\n    ";
    let early = core(wait, &give, end).replace(&format!("{over}{end}"), &format!("{end} {over}"));
    lying("the wake before it's over", &early, want, "deadlock");
    lying(
        "one woken at the end, of two",
        &core(wait, &give, "s.more.wake_one();"),
        want,
        "deadlock",
    );
    // A `Condvar` in the program's own words, and with the look at the
    // jobs before the look at how often it's been woken.
    let own = |body: &str| {
        let decls = format!(
            "
#[derive(Discard, Send, Sync)]
struct More {{ woken: Atomic<u32> }}

impl More {{
    fn wait(&self, m: &Mutex<Jobs>, f: fn(&mut Jobs) -> Option<Option<u32>>) -> Option<u32> {{
        loop {{ {body} }}
    }}

    fn wake_one(&self) {{ let _ = self.woken.fetch_add(1); self.woken.wake_one(); }}

    fn wake_all(&self) {{ let _ = self.woken.fetch_add(1); self.woken.wake_all(); }}
}}
"
        );
        let new = "More { woken: Atomic::new(0) }";
        let src = queue(&decls, new, wait, &give, end);
        src.replace("Atomic, Condvar, Mutex", "Atomic, Mutex")
    };
    let read = "let woken = self.woken.load();";
    let look = "if let Some(r) = m.lock(|q| f(q)) { return r; }";
    let sleep = "let _ = self.woken.wait(woken);";
    honest(
        "a condvar of its own",
        &own(&format!("{read} {look} {sleep}")),
        want,
    );
    lying(
        "looked before it read",
        &own(&format!("{look} {read} {sleep}")),
        want,
        "deadlock",
    );
}

/// Two threads take turns, each waiting for the other's: `$play` is how one
/// does. Every wake is one that nobody else's makes up for.
fn turns(play: &str) -> String {
    format!(
        "use core::num::wrapping_add;
use core::sync::{{Condvar, Mutex}};

/// Takes a turn, if it's `me` who's next: then it's the other.
fn take(turn: &mut u32, me: u32) -> Option<()> {{
    if *turn % 2 != me {{ return None; }}
    *turn = wrapping_add(*turn, 1);
    Some(())
}}

fn play(turn: &Mutex<u32>, mine: &Condvar, other: &Condvar, me: u32) {{
    for _ in 0..4u8 {{
        {play}
    }}
}}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {{
    let turn = Mutex::new(0u32);
    let (even, odd) = (Condvar::new(), Condvar::new());
    let second = os.threads.spawn(|| play(&turn, &odd, &even, 1));
    play(&turn, &even, &odd, 0);
    second.join();
    let mut out = os.stdout;
    out.line(&turn.into_inner())
}}
"
    )
}

/// `Condvar::wake_one`: each wakes the only thread that can go on, so one
/// that's missed is never made up for, as a queue's last `wake_all` would.
#[test]
fn each_wake_counts() {
    let want = "8\n";
    let wait = "mine.wait(turn, |t| take(t, me));";
    honest("turns", &turns(&format!("{wait} other.wake_one();")), want);
    lying(
        "the wake before the turn",
        &turns(&format!("other.wake_one(); {wait}")),
        want,
        "deadlock",
    );
}

/// A deadlock is shown where the program's own code waits, in every thread
/// that does.
#[test]
fn a_deadlock_says_where_each_waits() {
    let src = "use core::sync::{Atomic, Barrier};

fn come(meet: &Barrier) {
    let _ = meet.wait();
}

fn main(os: std::Os) with alloc {
    let door = Atomic::new(0u32);
    let meet = Barrier::new(3);
    let guest = os.threads.spawn(|| door.wait(0));
    let a = os.threads.spawn(|| come(&meet));
    let b = os.threads.spawn(|| come(&meet));
    let _ = guest.join();
    a.join();
    b.join();
}
";
    let checked = t_lang::check_source(src);
    let exe = checked.result.expect("it's right").lower();
    let mut term = interp::Captured::default();
    let ended = interp::run_shuffled(&exe, "main", &mut term, 1);
    let error = ended.result.expect_err("none of them goes on");
    let says = error.render_in(&checked.sources);
    let places = [
        "deadlock: every thread is waiting for another",
        "    let _ = guest.join();",
        "another thread waits here",
        "    let guest = os.threads.spawn(|| door.wait(0));",
        "2 more threads wait here",
        "    let _ = meet.wait();",
    ];
    let mut rest = says.as_str();
    for place in places {
        let at = rest.find(place);
        let at = at.unwrap_or_else(|| panic!("no `{place}` where it should be:\n{says}"));
        rest = &rest[at + place.len()..];
    }
}
