//! What the C compiler made, kept by what it was given, for the tests that
//! compile every program (`tests/compiled.rs`): CI compiles the same C on
//! each of its runs, and the C compiler was half of the time those took.
//! Of the 857 programs of `tests/t` that `t build --emit-c` makes C of,
//! 0.143.0's C was the same as 0.142.0's for 78%, and a change to neither
//! the backend nor what programs reach of the libraries changes none.
//! `t` itself keeps nothing: only a test says where, with `keep_in`.
//!
//! An entry is named by a hash of everything the compiler was given but
//! where it writes: its name, what its `--version` says, each argument in
//! order, and the C. Not the headers the C includes or the libraries it
//! links, which are the machine's: a directory is for one machine's image,
//! which CI's key for it names.

use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Where what the C compiler makes is kept, if a test said.
static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Keeps what the C compiler makes in directory `dir`, for the rest of
/// the process, and takes it from there when the compiler was given the
/// same before. The first call says where; any after it changes nothing.
/// The directory's entries that a run doesn't use are left for whatever
/// keeps it to remove: each one this process takes is touched, its time
/// changed to when.
pub fn keep_in(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = DIR.set(dir);
}

/// Where compiler `cc` would have kept what it makes of C program `c`
/// with arguments `args`, its output's and its input's names left out: in
/// the directory `keep_in` said, if it said one, and if `cc` says its
/// version.
pub(super) fn entry(cc: &str, args: &[String], c: &str) -> Option<PathBuf> {
    let dir = DIR.get()?;
    Some(dir.join(name(cc, &version(cc)?, args, c)))
}

/// The name of what compiler `cc`, whose version is `version`, makes of
/// C program `c` with arguments `args`: 32 hexadecimal digits, 128 bits
/// from two hashers that start apart, so two that differ share one only by
/// a chance no run of CI meets.
fn name(cc: &str, version: &str, args: &[String], c: &str) -> String {
    let mut name = String::new();
    for start in [0u8, 1] {
        let mut h = DefaultHasher::new();
        h.write_u8(start);
        for part in [cc, version]
            .into_iter()
            .chain(args.iter().map(String::as_str))
        {
            h.write_usize(part.len());
            h.write(part.as_bytes());
        }
        h.write_usize(c.len());
        h.write(c.as_bytes());
        name.push_str(&format!("{:016x}", h.finish()));
    }
    name
}

/// Puts what `entry` keeps at `out`, if it keeps anything, touching it.
/// On Unix `cp` copies it, as the C compiler writes what it makes, from a
/// process of its own: a copy this process wrote would be open for writing
/// in each program another of its threads started as it wrote, until that
/// program's own code replaced the test's, and the copy run meanwhile
/// fails, "Text file busy" (`compiled` on CI, once in its first few runs).
pub(super) fn take(entry: &Path, out: &Path) -> bool {
    if !entry.is_file() {
        return false;
    }
    #[cfg(unix)]
    let copied = std::process::Command::new("cp")
        .arg("--")
        .args([entry, out])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    #[cfg(not(unix))]
    let copied = std::fs::copy(entry, out).is_ok();
    if !copied {
        return false;
    }
    if let Ok(file) = std::fs::File::options().write(true).open(entry) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    true
}

/// Keeps what the compiler made at `out` as `entry`: whole, or not at all,
/// as another thread or process may be keeping the same.
pub(super) fn keep(out: &Path, entry: &Path) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let part = entry.with_extension(format!("{}-{n}.part", std::process::id()));
    if std::fs::copy(out, &part).is_ok() && std::fs::rename(&part, entry).is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

/// What compiler `cc` says its version is, asked once a process: none if
/// it can't say.
fn version(cc: &str) -> Option<String> {
    static SAID: Mutex<Vec<(String, Option<String>)>> = Mutex::new(Vec::new());
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = said.iter().find(|(name, _)| name == cc) {
        return v.clone();
    }
    let v = std::process::Command::new(cc)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    said.push((cc.to_string(), v.clone()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    /// Each thing the compiler is given names what it makes, and where an
    /// argument ends is part of it.
    #[test]
    fn a_name_is_of_all_the_compiler_is_given() {
        let base = name("clang", "18.1.3", &args(&["-O3", "-lm"]), "int main;");
        assert_eq!(base.len(), 32);
        assert_eq!(
            base,
            name("clang", "18.1.3", &args(&["-O3", "-lm"]), "int main;")
        );
        let others = [
            name("gcc", "18.1.3", &args(&["-O3", "-lm"]), "int main;"),
            name("clang", "19.1.0", &args(&["-O3", "-lm"]), "int main;"),
            name("clang", "18.1.3", &args(&["-O2", "-lm"]), "int main;"),
            name("clang", "18.1.3", &args(&["-O3"]), "int main;"),
            name("clang", "18.1.3", &args(&["-O3-lm"]), "int main;"),
            name("clang", "18.1.3", &args(&["-O3", "-lm"]), "int main; "),
        ];
        for other in others {
            assert_ne!(base, other);
        }
    }

    /// What's kept is taken whole, and taking it touches it.
    #[test]
    fn what_is_kept_is_taken_and_touched() {
        let dir = crate::scratch_dir("cache").unwrap();
        let (made, entry, out) = (dir.join("made"), dir.join("entry"), dir.join("out"));
        assert!(!take(&entry, &out));
        std::fs::write(&made, "a program").unwrap();
        keep(&made, &entry);
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&entry)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert!(take(&entry, &out));
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "a program");
        let touched = std::fs::metadata(&entry).unwrap().modified().unwrap();
        assert!(touched > old + std::time::Duration::from_secs(60));
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left.len(), 3, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What's taken runs, though other threads start programs as it's
    /// taken: one they start doesn't hold it open for writing.
    #[cfg(unix)]
    #[test]
    fn what_is_taken_runs_while_others_start_programs() {
        let dir = crate::scratch_dir("cache-busy").unwrap();
        let entry = dir.join("entry");
        std::fs::write(&entry, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&entry, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let busy: Vec<String> = std::thread::scope(|s| {
            let threads: Vec<_> = (0..8)
                .map(|t| {
                    let (dir, entry) = (&dir, &entry);
                    s.spawn(move || {
                        let mut busy = Vec::new();
                        for i in 0..100 {
                            let out = dir.join(format!("out-{t}-{i}"));
                            assert!(take(entry, &out));
                            if let Err(e) = std::process::Command::new(&out).status() {
                                busy.push(format!("{}: {e}", out.display()));
                            }
                        }
                        busy
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|t| t.join().unwrap())
                .collect()
        });
        assert!(busy.is_empty(), "{busy:#?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
