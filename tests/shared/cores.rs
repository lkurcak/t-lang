//! Work on every core, for the tests that check or run each of many
//! programs.

// Each test binary uses only some of this.
#![allow(dead_code)]

/// `f` of each of `items`, in order, worked out on as many threads as there
/// are cores. Each thread takes the next item as it finishes one, so a slow
/// one holds up only itself.
pub fn on_all_cores<P: Sync, R: Send>(items: &[P], f: impl Fn(&P) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut results: Vec<(usize, R)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads.min(items.len()))
            .map(|_| {
                s.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else {
                            return done;
                        };
                        done.push((i, f(item)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    results.sort_by_key(|&(i, _)| i);
    results.into_iter().map(|(_, r)| r).collect()
}
