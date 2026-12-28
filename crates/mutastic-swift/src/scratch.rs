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
        // One a process of the same id left behind goes first; one that can't be removed is someone
        // else's, and never used.
        let _ = std::fs::remove_dir_all(&path);
        create(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Makes the directory `path`, readable and writable by this person alone, and fails when anything
/// is there already: on a machine with other accounts the temporary directory is everyone's.
fn create(path: &Path) -> std::io::Result<()> {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix has a mode to set"))]
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn only_this_person_can_open_it_and_one_thats_taken_is_never_used() {
        use std::os::unix::fs::PermissionsExt as _;
        let scratch = Scratch::new("private").unwrap_or_else(|error| panic!("{error}"));
        let made = std::fs::metadata(scratch.path()).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(made.permissions().mode() & 0o777, 0o700);
        let taken = create(scratch.path()).map_err(|error| error.kind());
        assert_eq!(taken, Err(std::io::ErrorKind::AlreadyExists));
        let (theirs, link) = (scratch.path().join("theirs"), scratch.path().join("link"));
        std::fs::create_dir(&theirs).unwrap_or_else(|error| panic!("{error}"));
        std::os::unix::fs::symlink(&theirs, &link).unwrap_or_else(|error| panic!("{error}"));
        let linked = create(&link).map_err(|error| error.kind());
        assert_eq!(linked, Err(std::io::ErrorKind::AlreadyExists));
    }

    #[test]
    fn one_that_cant_be_made_is_an_error() {
        let parent = Scratch::new("no-parent").unwrap_or_else(|error| panic!("{error}"));
        let made = Scratch::in_dir(&parent.path().join("missing"), "child");
        let failed = made.map(|_| ()).map_err(|error| error.kind());
        assert_eq!(failed, Err(std::io::ErrorKind::NotFound));
    }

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
