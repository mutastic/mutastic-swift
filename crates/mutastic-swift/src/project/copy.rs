//! The copy of a package mutastic builds its mutants in: the whole package, every target's files,
//! not only the Swift sources. A package's C, C++, Objective-C and assembly targets, its headers,
//! module maps, resources and plugins are what its Swift targets build on (swift-nio's `NIOCore`
//! imports `CNIOAtomics`, a C target): a copy of the Swift alone can't build.
//!
//! Left out: what SwiftPM and Xcode write (`.build`, `.swiftpm`), the repository (`.git`), and the
//! AppleDouble `._*` files a copy from a Mac leaves, which are no source and needn't be UTF-8. A
//! symbolic link is copied as one, as a package's headers are sometimes links. A file whose bytes
//! haven't changed isn't written again, so the next build of the copy is incremental.
//!
//! A file or directory the package no longer has is removed from the copy, so a source renamed or
//! deleted since the last run isn't built beside its new self. What's in the copy that never came
//! from the package stays, so its builds stay warm: SwiftPM's and Xcode's own (`.build`,
//! `.swiftpm`, a `Package.resolved` at the top, `xcuserdata`), and the files a run says it writes
//! there ([`copy_package_keeping`]), its runtime and its probes.
//!
//! A warm build is only good where it was made: Clang's module cache names its own directory, so a
//! package moved since, or a `.build` a CI cache restores under another path, failed to build with
//! "was compiled with module cache path". [`forget_a_moved_build`] starts the copy's build afresh
//! then.

use std::fs;
use std::io;
use std::path::Path;

/// What a copy did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copied {
    /// Files written, new or changed.
    pub written: usize,
    /// Files already in the copy with the same bytes, left alone.
    pub unchanged: usize,
    /// AppleDouble `._*` files left out.
    pub apple_double: usize,
    /// Files and directories removed: the package no longer has them.
    pub removed: usize,
}

/// Copies the package at `from` into `to`, as [this module](self) says.
pub fn copy_package(from: &Path, to: &Path) -> io::Result<Copied> {
    copy_package_keeping(from, to, &[])
}

/// The same, keeping the files named `written` wherever they are in the copy: what the run writes
/// there itself.
pub fn copy_package_keeping(from: &Path, to: &Path, written: &[&str]) -> io::Result<Copied> {
    let mut copy = Copy {
        copied: Copied::default(),
        written,
    };
    copy.directory(from, to, true)?;
    Ok(copy.copied)
}

/// Where the copy's `.build` keeps the directory it was made in.
const MADE_IN: &str = ".build/mutastic-made-in";

/// Removes the copy's `.build` when it was made in another directory than `copy`, or when it says
/// nowhere (a copy older than this, which may have moved); then notes `copy` as where it's made.
/// Whether it was removed.
pub fn forget_a_moved_build(copy: &Path) -> io::Result<bool> {
    let build = copy.join(".build");
    let here = copy.to_string_lossy().into_owned();
    let made_in = fs::read_to_string(copy.join(MADE_IN)).ok();
    let moved = build.exists() && made_in.as_deref() != Some(here.as_str());
    if moved {
        fs::remove_dir_all(&build)?;
    }
    fs::create_dir_all(&build)?;
    fs::write(copy.join(MADE_IN), here)?;
    Ok(moved)
}

/// The directories a build writes, or a repository keeps, at the package's top.
const LEFT_OUT_AT_THE_TOP: [&str; 3] = [".build", ".swiftpm", ".git"];

/// What SwiftPM writes at the top of the copy as it builds there, when the package has none.
const WRITTEN_AT_THE_TOP: [&str; 1] = ["Package.resolved"];

/// What Xcode writes anywhere in the copy, by name: its state for the user inside a project or
/// workspace.
const WRITTEN_ANYWHERE: [&str; 1] = ["xcuserdata"];

/// A copy under way: what it did so far, and the names the run writes in it.
struct Copy<'a> {
    copied: Copied,
    written: &'a [&'a str],
}

impl Copy<'_> {
    fn directory(&mut self, from: &Path, to: &Path, top: bool) -> io::Result<()> {
        fs::create_dir_all(to)?;
        let mut package_has = std::collections::BTreeSet::new();
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if text.starts_with("._") {
                self.copied.apple_double += 1;
                continue;
            }
            if top && LEFT_OUT_AT_THE_TOP.contains(&text.as_ref()) {
                continue;
            }
            package_has.insert(name.clone());
            let kind = entry.file_type()?;
            let target = to.join(&name);
            if kind.is_symlink() {
                copy_link(&entry.path(), &target, &mut self.copied)?;
            } else if kind.is_dir() {
                self.directory(&entry.path(), &target, false)?;
            } else {
                copy_file(&entry.path(), &target, &mut self.copied)?;
            }
        }
        self.remove_what_the_package_lacks(to, &package_has, top)
    }

    /// Removes each entry of `to` that isn't among `package_has`, unless a build or the run wrote
    /// it.
    fn remove_what_the_package_lacks(
        &mut self,
        to: &Path,
        package_has: &std::collections::BTreeSet<std::ffi::OsString>,
        top: bool,
    ) -> io::Result<()> {
        for entry in fs::read_dir(to)? {
            let entry = entry?;
            let name = entry.file_name();
            let text = name.to_string_lossy();
            let written_here = WRITTEN_ANYWHERE.contains(&text.as_ref())
                || self.written.contains(&text.as_ref())
                || (top
                    && (LEFT_OUT_AT_THE_TOP.contains(&text.as_ref())
                        || WRITTEN_AT_THE_TOP.contains(&text.as_ref())));
            if package_has.contains(&name) || written_here {
                continue;
            }
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
            self.copied.removed += 1;
        }
        Ok(())
    }
}

fn copy_file(from: &Path, to: &Path, copied: &mut Copied) -> io::Result<()> {
    let bytes = fs::read(from)?;
    match fs::read(to) {
        Ok(existing) if existing == bytes => copied.unchanged += 1,
        _ => {
            fs::write(to, bytes)?;
            copied.written += 1;
        }
    }
    Ok(())
}

fn copy_link(from: &Path, to: &Path, copied: &mut Copied) -> io::Result<()> {
    let points_to = fs::read_link(from)?;
    if fs::read_link(to).is_ok_and(|existing| existing == points_to) {
        copied.unchanged += 1;
        return Ok(());
    }
    match fs::remove_file(to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    link(&points_to, to)?;
    copied.written += 1;
    Ok(())
}

#[cfg(unix)]
fn link(points_to: &Path, at: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(points_to, at)
}

#[cfg(windows)]
fn link(points_to: &Path, at: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(points_to, at)
}
