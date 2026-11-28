//! The copy of a package mutastic builds its mutants in: the whole package, every target's files,
//! not only the Swift sources. A package's C, C++, Objective-C and assembly targets, its headers,
//! module maps, resources and plugins are what its Swift targets build on (swift-nio's `NIOCore`
//! imports `CNIOAtomics`, a C target): a copy of the Swift alone can't build.
//!
//! Left out: what SwiftPM and Xcode write (`.build`, `.swiftpm`), the repository (`.git`), and the
//! AppleDouble `._*` files a copy from a Mac leaves, which are no source and needn't be UTF-8. A
//! symbolic link is copied as one, as a package's headers are sometimes links. A file whose bytes
//! haven't changed isn't written again, so the next build of the copy is incremental.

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
}

/// Copies the package at `from` into `to`, as [this module](self) says.
pub fn copy_package(from: &Path, to: &Path) -> io::Result<Copied> {
    let mut copied = Copied::default();
    copy_directory(from, to, &mut copied, true)?;
    Ok(copied)
}

/// The directories a build writes, or a repository keeps, at the package's top.
const LEFT_OUT_AT_THE_TOP: [&str; 3] = [".build", ".swiftpm", ".git"];

fn copy_directory(from: &Path, to: &Path, copied: &mut Copied, top: bool) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if text.starts_with("._") {
            copied.apple_double += 1;
            continue;
        }
        if top && LEFT_OUT_AT_THE_TOP.contains(&text.as_ref()) {
            continue;
        }
        let kind = entry.file_type()?;
        let target = to.join(&name);
        if kind.is_symlink() {
            copy_link(&entry.path(), &target, copied)?;
        } else if kind.is_dir() {
            copy_directory(&entry.path(), &target, copied, false)?;
        } else {
            copy_file(&entry.path(), &target, copied)?;
        }
    }
    Ok(())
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
