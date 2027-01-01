//! Editor-readable copies of the sources built into this binary. Ordinary
//! `file:` URIs work with any LSP client; no virtual-document extension is
//! needed. They're in `t`'s cache, in a directory named by what's in them, so
//! each server of a build gives the same URIs, and another build's are never
//! taken for these, even when the compiler's package version hasn't changed.

use crate::load::LIBRARIES;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) struct LibrarySources {
    /// Where this build's copies are.
    root: PathBuf,
    /// Where every build's are, each in a directory of its own, if they're
    /// in the cache.
    every: Option<PathBuf>,
}

/// The name of this build's copies: a hash of each file's name and text,
/// FNV-1a, as a checkout's is (`load/git.rs`).
fn name() -> String {
    let parts = LIBRARIES.iter().flat_map(|(name, files, _)| {
        std::iter::once(*name).chain(files.iter().flat_map(|(file, text)| [*file, *text]))
    });
    let bytes = parts.flat_map(|p| p.bytes().chain([0xff]));
    let hash = bytes.fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Sees that each library's file is in `root`, as it's in this binary, and
/// read-only: one that's there already is left as it is.
fn put(root: &Path) -> io::Result<()> {
    for (name, files, _) in LIBRARIES {
        for (file, text) in files {
            put_file(&root.join(name).join(file), text)?;
        }
    }
    Ok(())
}

/// Sees that `text` is at `path`. It's written beside, then moved there
/// whole, as other servers may be looking, or putting it there too.
fn put_file(path: &Path, text: &str) -> io::Result<()> {
    let there = || fs::read(path).is_ok_and(|bytes| bytes == text.as_bytes());
    if there() {
        return Ok(());
    }
    // A module of a module's is in a directory of its own, `float/dec.t`.
    fs::create_dir_all(path.parent().expect("a file is in a directory"))?;
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let part = path.with_extension(format!("{}-{n}.part", std::process::id()));
    let put = (|| {
        fs::write(&part, text)?;
        let mut permissions = fs::metadata(&part)?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&part, permissions)?;
        fs::rename(&part, path)
    })();
    if put.is_err() {
        let _ = fs::remove_file(&part);
    }
    // Windows moves nothing over a read-only file: another server's, put
    // there since, is the same.
    put.or_else(|e| if there() { Ok(()) } else { Err(e) })
}

impl LibrarySources {
    /// The copies in `t`'s cache, which stay there, so that a file of theirs
    /// that an editor opens again is still a library's; or, if there's no
    /// cache it can write in, in a temporary directory of this server's own.
    pub(super) fn new() -> io::Result<Self> {
        // The unit tests', not that of who runs them.
        let cache = match cfg!(test) {
            true => Some(std::env::temp_dir().join("t-lang-unit-tests")),
            false => crate::load::cache_dir(),
        };
        if let Some(cache) = cache
            && let Ok(copies) = Self::in_cache(&cache)
        {
            return Ok(copies);
        }
        let root = crate::scratch_dir("lsp-sources").map_err(io::Error::other)?;
        put(&root)?;
        Ok(Self { root, every: None })
    }

    /// The copies in `cache`, made if they aren't there.
    fn in_cache(cache: &Path) -> io::Result<Self> {
        let every = std::path::absolute(cache)?.join("sources");
        let root = every.join(name());
        put(&root)?;
        Ok(Self {
            root,
            every: Some(every),
        })
    }

    /// Is the file at `path` a copy of a library's, this build's or
    /// another's? An editor may have open still what it opened with the `t`
    /// before, and a library's file checked as a program of the user's is
    /// told that only a library can say what it says.
    pub(super) fn is_copy(&self, path: &Path) -> bool {
        self.source(path).is_some() || self.every.as_ref().is_some_and(|e| path.starts_with(e))
    }

    /// The on-disk copy of a compiler source path such as `<core>/option.t`.
    pub(super) fn path(&self, path: &Path) -> Option<PathBuf> {
        LIBRARIES.iter().find_map(|(name, files, dir)| {
            let file = path.strip_prefix(dir).ok()?;
            files
                .iter()
                .any(|(f, _)| file == Path::new(f))
                .then(|| self.root.join(name).join(file))
        })
    }

    /// Recognize only this server's exported files, never a program's files
    /// with similar names. Their semantic text always comes from the binary.
    pub(super) fn source(&self, path: &Path) -> Option<&'static str> {
        let path = path.strip_prefix(&self.root).ok()?;
        LIBRARIES.iter().find_map(|(name, files, _)| {
            let file = path.strip_prefix(name).ok()?;
            files
                .iter()
                .find(|(f, _)| file == Path::new(f))
                .map(|(_, text)| *text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files under `dir`, by their paths in it.
    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut dirs = vec![dir.to_path_buf()];
        while let Some(d) = dirs.pop() {
            for entry in fs::read_dir(d).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => dirs.push(path),
                    false => found.push(path.strip_prefix(dir).unwrap().to_path_buf()),
                }
            }
        }
        found
    }

    fn whole(copies: &LibrarySources) -> bool {
        LIBRARIES.iter().all(|(name, files, _)| {
            files.iter().all(|(file, text)| {
                fs::read_to_string(copies.root.join(name).join(file)).is_ok_and(|t| t == *text)
            })
        })
    }

    /// Servers that start at once make one directory between them, each
    /// finds it whole, and none leaves a part of a file.
    #[test]
    fn servers_that_start_at_once_share_one() {
        let cache = crate::scratch_dir("lsp-shared").unwrap();
        std::thread::scope(|s| {
            for _ in 0..16 {
                s.spawn(|| assert!(whole(&LibrarySources::in_cache(&cache).unwrap())));
            }
        });
        let made = files(&cache);
        assert!(
            made.iter()
                .all(|p| p.starts_with(Path::new("sources").join(name()))),
            "{made:?}"
        );
        let all: usize = LIBRARIES.iter().map(|(_, files, _)| files.len()).sum();
        assert_eq!(made.len(), all, "{made:?}");
        let _ = fs::remove_dir_all(&cache);
    }

    /// What clears a cache may take some of its files and leave the rest:
    /// the next server puts back what isn't there, or isn't as it was.
    #[test]
    fn a_copy_that_went_is_put_back() {
        let cache = crate::scratch_dir("lsp-cleared").unwrap();
        let copies = LibrarySources::in_cache(&cache).unwrap();
        let (gone, cut) = (
            copies.root.join("core").join("option.t"),
            copies.root.join("alloc").join("list.t"),
        );
        fs::remove_file(&gone).unwrap();
        if cfg!(unix) {
            fs::remove_file(&cut).unwrap();
            fs::write(&cut, "pub struct List").unwrap();
        }
        assert!(!whole(&copies));
        let again = LibrarySources::in_cache(&cache).unwrap();
        assert!(whole(&again));
        assert_eq!(again.root, copies.root);
        assert!(fs::metadata(&gone).unwrap().permissions().readonly());
        let _ = fs::remove_dir_all(&cache);
    }

    /// Another build's copies are a library's too, though not this one's,
    /// whose text is what they'd be read as; a file beside them is neither.
    #[test]
    fn another_builds_copies_are_a_librarys() {
        let cache = crate::scratch_dir("lsp-other").unwrap();
        let copies = LibrarySources::in_cache(&cache).unwrap();
        let other = cache.join("sources").join("0123456789abcdef");
        let list = other.join("alloc").join("list.t");
        assert!(copies.is_copy(&list));
        assert_eq!(copies.source(&list), None);
        assert!(copies.is_copy(&copies.path(Path::new("<alloc>/list.t")).unwrap()));
        assert!(!copies.is_copy(&cache.join("git").join("x").join("lib.t")));
        let _ = fs::remove_dir_all(&cache);
    }
}
