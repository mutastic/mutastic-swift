//! A directory of the temporary directory's, removed when it's dropped, a panic's unwinding
//! included: a test that copies a package to build it leaves no copy behind. Each took 65 MB, and
//! hundreds of them, left by test runs, filled the disk on two machines.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A directory that's gone once this is.
#[derive(Debug)]
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// A new, empty directory in the temporary directory, `mutastic-swift-<name>-…`, unique to this
    /// process and call.
    pub fn new(name: &str) -> std::io::Result<Self> {
        Self::in_dir(&std::env::temp_dir(), name)
    }

    /// The same, in `parent`.
    pub fn in_dir(parent: &Path, name: &str) -> std::io::Result<Self> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let path = parent.join(format!(
            "mutastic-swift-{name}-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_directory_goes_with_it_and_with_a_panic() {
        let parent = Scratch::new("parent").unwrap_or_else(|error| panic!("{error}"));
        let kept = {
            let scratch =
                Scratch::in_dir(parent.path(), "kept").unwrap_or_else(|error| panic!("{error}"));
            std::fs::write(scratch.path().join("a"), "x").unwrap_or_else(|error| panic!("{error}"));
            scratch.path().to_path_buf()
        };
        assert!(!kept.exists());
        let within = parent.path().to_path_buf();
        let unwound = std::panic::catch_unwind(move || {
            let scratch = Scratch::in_dir(&within, "panicked").unwrap_or_else(|e| panic!("{e}"));
            std::fs::create_dir_all(scratch.path().join("deep/er")).unwrap_or_default();
            panic!("a test that fails");
        });
        assert!(unwound.is_err());
        let left: Vec<_> = std::fs::read_dir(parent.path())
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
        let gone = parent.path().to_path_buf();
        drop(parent);
        assert!(!gone.exists());
    }
}
