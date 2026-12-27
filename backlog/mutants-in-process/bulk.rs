//! Checks every program of a file, programs apart by a line of `\u{1}`, each on one of many threads,
//! and says of each by its number: `OK`, if it's taken (and builds, and `t fmt` keeps it), `PANIC` or
//! `FMT` and why, `SLOW` and its seconds. Of one that's refused, nothing.
//!
//!     cp backlog/mutants-in-process/bulk.rs examples/
//!     cargo run --profile quick --example bulk -- FILE THREADS
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });

/// What there is to say of `p`, if anything.
fn said(p: &str) -> Option<String> {
    let (path, none) = (Path::new("a.t"), &t_lang::no_files);
    if t_lang::check_only_files(path, p, none).result.is_err() {
        return None;
    }
    let target = t_lang::Target::Hosted;
    let options = t_lang::cgen::Options { lines: false, target, release: true };
    let _ = t_lang::build_c(path, p, none, options);
    Some(match t_lang::fmt::format(p) {
        Ok(once) if t_lang::fmt::format(&once).is_ok_and(|twice| twice == once) => "OK".to_string(),
        Ok(_) => "FMT another program the second time".to_string(),
        Err(e) => format!("FMT {e:?}").replace('\n', " "),
    })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let all = std::fs::read_to_string(&args[1]).unwrap();
    let programs: Vec<&str> = all.split("\n\u{1}\n").collect();
    std::panic::set_hook(Box::new(|i| {
        LAST.with(|l| *l.borrow_mut() = i.to_string().replace('\n', " "));
    }));
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..args[2].parse().unwrap() {
            // As the threads that check bodies have.
            let thread = std::thread::Builder::new().stack_size(64 << 20);
            let work = || {
                while let Some((i, p)) = Some(next.fetch_add(1, Ordering::Relaxed))
                    .and_then(|i| Some((i, programs.get(i)?)))
                {
                    let start = std::time::Instant::now();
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
    });
    println!("done: {} programs", programs.len());
}
