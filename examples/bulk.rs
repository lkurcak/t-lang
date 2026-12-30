//! Checks every program of a file, programs apart by a line of `\u{1}`, each on one of many threads,
//! and says of each by its number: `OK`, if it's taken (and builds, and `t fmt` keeps it), `PANIC` or
//! `FMT` and why, `SLOW` and its seconds, or `HANG`, if it's been 20 seconds. Of one that's refused,
//! nothing.
//!
//!     python3 scripts/tokens.py FILE COUNT SEED
//!     cargo run --profile quick --example bulk -- FILE THREADS
//!
//! `scripts/tokens.py` writes such files, of mutants of `tests/t`.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// How long a program may take before it's said to never end.
const LONG: Duration = Duration::from_secs(20);

thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });

/// What there is to say of `p`, if anything.
fn said(p: &str) -> Option<String> {
    let (path, none) = (Path::new("a.t"), &t_lang::no_files);
    if t_lang::check_only_files(path, p, none).result.is_err() {
        return None;
    }
    let options = t_lang::cgen::Options {
        lines: false,
        target: t_lang::Target::Hosted,
        release: true,
    };
    let _ = t_lang::build_c(path, p, none, options);
    Some(match t_lang::fmt::format(p) {
        Ok(once) if t_lang::fmt::format(&once).is_ok_and(|twice| twice == once) => "OK".to_string(),
        Ok(_) => "FMT another program the second time".to_string(),
        Err(e) => format!("FMT {e:?}").replace('\n', " "),
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, file, threads] = args.as_slice() else {
        eprintln!("usage: bulk FILE THREADS");
        std::process::exit(2);
    };
    let all = std::fs::read_to_string(file).expect("a file of programs");
    let programs: Vec<&str> = all.split("\n\u{1}\n").collect();
    std::panic::set_hook(Box::new(|i| {
        LAST.with(|l| *l.borrow_mut() = i.to_string().replace('\n', " "));
    }));
    let next = AtomicUsize::new(0);
    // What each thread is on, and since when, until there's nothing left.
    let on: Vec<Mutex<Option<(usize, Instant)>>> = (0..threads.parse().expect("a number"))
        .map(|_| Mutex::new(Some((0, Instant::now()))))
        .collect();
    std::thread::scope(|s| {
        for on in &on {
            // As the threads that check bodies have.
            let thread = std::thread::Builder::new().stack_size(t_lang::CHECK_STACK_SIZE);
            let work = || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let start = Instant::now();
                    let p = programs.get(i);
                    *on.lock().unwrap() = p.map(|_| (i, start));
                    let Some(p) = p else { return };
                    match catch_unwind(AssertUnwindSafe(|| said(p))) {
                        Ok(None) => {}
                        Ok(Some(said)) => println!("{i} {said}"),
                        Err(_) => println!("{i} PANIC {}", LAST.with(|l| l.borrow().clone())),
                    }
                    if start.elapsed().as_secs() > 3 {
                        println!("{i} SLOW {}", start.elapsed().as_secs());
                    }
                }
            };
            thread.spawn_scoped(s, work).unwrap();
        }
        // Once all that's left are those that take too long, it's over.
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let left: Vec<_> = on.iter().filter_map(|on| *on.lock().unwrap()).collect();
            if left.iter().all(|(_, since)| since.elapsed() > LONG) {
                left.iter().for_each(|(i, _)| println!("{i} HANG"));
                println!("done: {} programs", programs.len());
                std::process::exit(0);
            }
        }
    });
}
