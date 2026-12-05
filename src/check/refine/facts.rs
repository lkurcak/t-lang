//! What's known on a path: its facts, in the order they were learned,
//! sharing those it had where it parted from the paths beside it.

use super::logic::Formula;
use std::rc::Rc;

/// The facts known on a path, in the order they were learned. A copy
/// shares the facts it was copied with, once `share` has put them where it
/// can: each of n paths that part from a long one, as each `?` does,
/// holds only what it learns after, and copying one takes as long as
/// that (step 122). Every way of reading the facts reads the same list a
/// `Vec` of them was.
#[derive(Default)]
pub(super) struct Facts {
    /// What was known before `own`: shared with other paths, maybe.
    before: Option<Rc<Chunk>>,
    own: Vec<Formula>,
}

/// Facts that paths may share, after the ones `before` has.
struct Chunk {
    before: Option<Rc<Chunk>>,
    /// How many facts are before these.
    start: usize,
    facts: Vec<Formula>,
}

impl Chunk {
    fn end(&self) -> usize {
        self.start + self.facts.len()
    }
}

impl Drop for Chunk {
    /// One chunk at a time, not by recursion: a path may have a chunk for
    /// each line of a long body.
    fn drop(&mut self) {
        let mut at = self.before.take();
        while let Some(c) = at {
            match Rc::try_unwrap(c) {
                Ok(mut c) => at = c.before.take(),
                Err(_) => break,
            }
        }
    }
}

impl Clone for Facts {
    /// Shares what was shared, and copies the rest: after `share`, nothing.
    fn clone(&self) -> Self {
        Facts {
            before: self.before.clone(),
            own: self.own.clone(),
        }
    }
}

impl Facts {
    /// Puts the facts where a copy shares them.
    pub(super) fn share(&mut self) {
        if self.own.is_empty() {
            return;
        }
        // Where nothing else has the last chunk yet, they go in it.
        if let Some(c) = self.before.as_mut().and_then(Rc::get_mut) {
            c.facts.append(&mut self.own);
            return;
        }
        let start = self.shared_len();
        self.before = Some(Rc::new(Chunk {
            before: self.before.take(),
            start,
            facts: std::mem::take(&mut self.own),
        }));
    }

    fn shared_len(&self) -> usize {
        self.before.as_ref().map_or(0, |c| c.end())
    }

    pub(super) fn len(&self) -> usize {
        self.shared_len() + self.own.len()
    }

    pub(super) fn push(&mut self, f: Formula) {
        self.own.push(f);
    }

    pub(super) fn extend(&mut self, fs: impl IntoIterator<Item = Formula>) {
        self.own.extend(fs);
    }

    /// The `i`th fact.
    pub(super) fn get(&self, i: usize) -> Option<&Formula> {
        let shared = self.shared_len();
        if i >= shared {
            return self.own.get(i - shared);
        }
        let mut c = self.before.as_deref()?;
        while c.start > i {
            c = c.before.as_deref().expect("chunks from the first fact");
        }
        c.facts.get(i - c.start)
    }

    /// The chunks, the first first.
    fn chunks(&self) -> Vec<&Chunk> {
        let mut all = Vec::new();
        let mut at = self.before.as_deref();
        while let Some(c) = at {
            all.push(c);
            at = c.before.as_deref();
        }
        all.reverse();
        all
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Formula> {
        self.iter_from(0)
    }

    /// The facts after the first `i`.
    pub(super) fn iter_from(&self, i: usize) -> impl Iterator<Item = &Formula> {
        let shared = self.shared_len();
        let chunks = (self.chunks().into_iter())
            .filter(move |c| c.end() > i)
            .flat_map(move |c| c.facts[i.saturating_sub(c.start)..].iter());
        let own = &self.own[i.saturating_sub(shared).min(self.own.len())..];
        chunks.chain(own)
    }

    /// The first `n` facts, sharing what these share.
    pub(super) fn prefix(&self, n: usize) -> Facts {
        let shared = self.shared_len();
        if n >= shared {
            let own = self.own[..(n - shared).min(self.own.len())].to_vec();
            return Facts {
                before: self.before.clone(),
                own,
            };
        }
        let mut at = self.before.as_ref();
        while let Some(c) = at {
            if c.start < n {
                return Facts {
                    before: c.before.clone(),
                    own: c.facts[..n - c.start].to_vec(),
                };
            }
            if c.start == n {
                return Facts {
                    before: c.before.clone(),
                    own: Vec::new(),
                };
            }
            at = c.before.as_ref();
        }
        Facts::default()
    }

    /// Back to the first `n` facts.
    pub(super) fn truncate(&mut self, n: usize) {
        let shared = self.shared_len();
        if n >= shared {
            self.own.truncate(n - shared);
        } else {
            *self = self.prefix(n);
        }
    }

    /// How many facts every one of `all` begins with alike.
    pub(super) fn shared(all: &[&Facts]) -> usize {
        let Some((first, rest)) = all.split_first() else {
            return 0;
        };
        // The chunks they all have are the same facts.
        let chunks: Vec<Vec<&Chunk>> = all.iter().map(|f| f.chunks()).collect();
        let alike = (0..chunks[0].len())
            .take_while(|&k| {
                (chunks[1..].iter())
                    .all(|c| c.get(k).is_some_and(|c| std::ptr::eq(*c, chunks[0][k])))
            })
            .count();
        let from = alike.checked_sub(1).map_or(0, |k| chunks[0][k].end());
        let mut each: Vec<_> = rest.iter().map(|f| f.iter_from(from)).collect();
        let mut n = from;
        for f in first.iter_from(from) {
            if !each.iter_mut().all(|e| e.next() == Some(f)) {
                break;
            }
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::refine::logic::Lin;

    fn fact(i: u32) -> Formula {
        Formula::le(&Lin::var(i % 5), &Lin::constant(i128::from(i))).expect("small")
    }

    /// Facts, and the plain list of them they should read as, changed the
    /// same ways at random: pushed to, shared, copied, cut back and taken
    /// a prefix of.
    #[test]
    fn facts_read_as_the_list_they_are() {
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut r = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..300 {
            let mut paths: Vec<(Facts, Vec<Formula>)> = vec![Default::default()];
            for _ in 0..60 {
                let k = (r() as usize) % paths.len();
                match r() % 6 {
                    0 | 1 => {
                        let f = fact((r() % 40) as u32);
                        paths[k].0.push(f.clone());
                        paths[k].1.push(f);
                    }
                    2 => paths[k].0.share(),
                    3 if paths.len() < 6 => {
                        paths[k].0.share();
                        let copy = (paths[k].0.clone(), paths[k].1.clone());
                        paths.push(copy);
                    }
                    4 => {
                        let n = (r() as usize) % (paths[k].1.len() + 2);
                        paths[k].0.truncate(n);
                        paths[k].1.truncate(n);
                    }
                    _ => {
                        let n = (r() as usize) % (paths[k].1.len() + 2);
                        let prefix = paths[k].0.prefix(n);
                        let plain = paths[k].1[..n.min(paths[k].1.len())].to_vec();
                        paths[k] = (prefix, plain);
                    }
                }
                for (facts, plain) in &paths {
                    assert_eq!(facts.len(), plain.len());
                    assert!(facts.iter().eq(plain.iter()));
                    let i = (r() as usize) % (plain.len() + 2);
                    assert_eq!(facts.get(i), plain.get(i));
                    assert!(facts.iter_from(i).eq(plain.iter().skip(i)));
                }
                let all: Vec<&Facts> = paths.iter().map(|(f, _)| f).collect();
                let plain = (0..)
                    .take_while(|&i| {
                        let first = paths[0].1.get(i);
                        first.is_some() && paths.iter().all(|(_, p)| p.get(i) == first)
                    })
                    .count();
                assert_eq!(Facts::shared(&all), plain);
            }
        }
    }

    /// A path with a chunk for each of many lines goes without using up
    /// the stack.
    #[test]
    fn a_long_path_is_dropped() {
        let mut facts = Facts::default();
        let mut held = Vec::new();
        for i in 0..200_000 {
            facts.push(fact(i));
            facts.share();
            held.push(facts.clone());
        }
        drop(facts);
        drop(held);
    }
}
