//! The programs of `tests/t`, which `golden.rs`, `node_ids.rs` and
//! `renaming.rs` go through, and what each is called.

use std::fs;
use std::path::{Path, PathBuf};

/// The first file of every program in `tests/t`, in order: `tests/t/*.t`
/// and `tests/t/*/main.t`, or `tests/t/*/lib.t` for a library alone.
pub fn programs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/t");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|p| match p.is_dir() {
            true if !p.join("main.t").exists() => Some(p.join("lib.t")),
            true => Some(p.join("main.t")),
            false => p.extension().is_some_and(|ext| ext == "t").then_some(p),
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no tests found in {}", dir.display());
    paths
}

/// What a test is called: its file's name, or its directory's.
pub fn name(path: &Path) -> String {
    let path = match path
        .file_name()
        .is_some_and(|n| n == "main.t" || n == "lib.t")
    {
        true => path.parent().unwrap(),
        false => path,
    };
    path.file_name().unwrap().to_string_lossy().into_owned()
}
