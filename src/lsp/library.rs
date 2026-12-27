//! Editor-readable copies of the sources built into this binary. Ordinary
//! `file:` URIs work with any LSP client; no virtual-document extension is
//! needed. A private directory per server avoids reusing another build's
//! sources, even when the compiler's package version hasn't changed.

use crate::load::LIBRARIES;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) struct LibrarySources {
    root: PathBuf,
}

impl LibrarySources {
    pub(super) fn new() -> io::Result<Self> {
        let root = crate::scratch_dir("lsp-sources").map_err(io::Error::other)?;
        for (name, files, _) in LIBRARIES {
            let dir = root.join(name);
            fs::create_dir(&dir)?;
            for (file, text) in files {
                let path = dir.join(file);
                // A module of a module's is in a directory of its own,
                // `float/dec.t`.
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&path, text.as_bytes())?;
                let mut permissions = fs::metadata(&path)?.permissions();
                permissions.set_readonly(true);
                fs::set_permissions(path, permissions)?;
            }
        }
        // Keep the files after shutdown: an editor may still have a link
        // or buffer open. The operating system can clear its temp directory.
        Ok(Self { root })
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
