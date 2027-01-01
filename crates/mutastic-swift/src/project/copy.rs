//! The copy of a package mutastic builds its mutants in: the whole package, every target's files,
//! not only the Swift sources. A package's C, C++, Objective-C and assembly targets, its headers,
//! module maps, resources and plugins are what its Swift targets build on (swift-nio's `NIOCore`
//! imports `CNIOAtomics`, a C target): a copy of the Swift alone can't build.
//!
//! Left out: what SwiftPM and Xcode write (`.build`, `.swiftpm`), the repository (`.git`), and the
//! AppleDouble `._*` files a copy from a Mac leaves, which are no source and needn't be UTF-8. A
//! file whose bytes haven't changed isn't written again, so the next build of the copy is
//! incremental. That goes for what a run writes there too, its mutants most of all: the project's
//! source written over a mutated one, and the same mutants then written again, would have a run of
//! code that hasn't changed compile all of it. So a run says which files it mutates, and they're
//! left to it ([`copy_package_to_mutate`]).
//!
//! A symbolic link is copied as one, as a package's headers are sometimes links, and one that leads
//! out of the package leads to the same place. So a path in the copy may be the project's own file,
//! and writing to it would write there: whatever a run writes in the copy, it [`own`]s first.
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
use std::path::{Component, Path, PathBuf};

use crate::project::second;
use crate::project::xcode::normal;

/// What a copy did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copied {
    /// Files written, new or changed.
    pub written: usize,
    /// Files already in the copy with the same bytes, or the run's to write, left alone.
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
    copy_package_to_mutate(from, to, written, &[])
}

/// The same, leaving each file of `mutated`, in the copy, that's there already as the last run left
/// it: this one writes it, mutants and all, when it isn't what it should be. Nothing is written in
/// the second the copy's last build ended in ([`second`]).
pub fn copy_package_to_mutate(
    from: &Path,
    to: &Path,
    written: &[&str],
    mutated: &[&Path],
) -> io::Result<Copied> {
    second::wait_for_the_last_run(to);
    let mut copy = Copy {
        copied: Copied::default(),
        written,
        mutated,
        package: fs::canonicalize(from)?,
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
    /// The files in the copy the run writes its mutants in.
    mutated: &'a [&'a Path],
    /// The package's own directory, whole, which a link may lead out of.
    package: PathBuf,
}

impl Copy<'_> {
    fn directory(&mut self, from: &Path, to: &Path, top: bool) -> io::Result<()> {
        make_way(to, fs::Metadata::is_dir).and_then(|()| fs::create_dir_all(to))?;
        let entries: Vec<fs::DirEntry> = fs::read_dir(from).and_then(Iterator::collect)?;
        let mut package_has = std::collections::BTreeSet::new();
        entries
            .iter()
            .try_for_each(|entry| {
                let name = entry.file_name();
                let text = name.to_string_lossy();
                if text.starts_with("._") {
                    self.copied.apple_double += 1;
                    return Ok(());
                }
                if top && LEFT_OUT_AT_THE_TOP.contains(&text.as_ref()) {
                    return Ok(());
                }
                package_has.insert(name.clone());
                self.entry(entry, &to.join(&name))
            })
            .and_then(|()| self.remove_what_the_package_lacks(to, &package_has, top))
    }

    /// Copies `entry`, whatever it is, to `to`.
    fn entry(&mut self, entry: &fs::DirEntry, to: &Path) -> io::Result<()> {
        let from = entry.path();
        if self.mutated.contains(&to) && fs::symlink_metadata(to).is_ok_and(|there| there.is_file())
        {
            self.copied.unchanged += 1;
            return Ok(());
        }
        entry.file_type().and_then(|kind| {
            if kind.is_symlink() {
                self.link(&from, to)
            } else if kind.is_dir() {
                self.directory(&from, to, false)
            } else {
                copy_file(&from, to, &mut self.copied)
            }
        })
    }

    /// The link at `from`, at `to`: to the same place in the copy, or outside the package to the
    /// same place there, which a relative one wouldn't find from the copy's directory.
    fn link(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let (holds, mut points_to) = fs::canonicalize(from.parent().unwrap_or(Path::new(".")))
            .and_then(|holds| fs::read_link(from).map(|points_to| (holds, points_to)))?;
        let whole = normal(&holds.join(&points_to));
        if !whole.starts_with(&self.package) {
            points_to = whole;
        }
        if fs::read_link(to).is_ok_and(|existing| existing == points_to) {
            self.copied.unchanged += 1;
            return Ok(());
        }
        make_way(to, |_| false).and_then(|()| link(&points_to, to))?;
        self.copied.written += 1;
        Ok(())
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

/// Makes `path`, in `copy`, the copy's alone, so a run can write to it: each link on the way to it,
/// or at its end, becomes what it leads to, a file copied and a directory with a link to each thing
/// in it. An error for a path that isn't in `copy`: nothing is written outside it.
pub fn own(copy: &Path, path: &Path) -> io::Result<()> {
    let refused = || {
        io::Error::other(format!(
            "{} isn't in mutastic's copy, {}, and it writes nowhere else",
            path.display(),
            copy.display()
        ))
    };
    let (top, whole) = (normal(copy), normal(path));
    let inside = whole.strip_prefix(&top).map_err(|_| refused())?;
    if inside
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(refused());
    }
    let mut here = copy.to_path_buf();
    for part in inside.components() {
        here.push(part);
        if fs::symlink_metadata(&here).is_ok_and(|there| there.is_symlink()) {
            unlink(&here)?;
        }
    }
    Ok(())
}

/// Puts what the link at `at` leads to in its place; one that leads nowhere is only removed.
fn unlink(at: &Path) -> io::Result<()> {
    let leads_to = fs::canonicalize(at);
    let removed = fs::remove_file(at);
    match leads_to {
        Err(_) => removed,
        Ok(directory) if directory.is_dir() => removed
            .and_then(|()| fs::create_dir(at))
            .and_then(|()| fs::read_dir(&directory))
            .and_then(|mut entries| {
                entries.try_for_each(|entry| {
                    entry.and_then(|entry| link(&entry.path(), &at.join(entry.file_name())))
                })
            }),
        Ok(file) => removed.and_then(|()| fs::copy(&file, at)).map(|_| ()),
    }
}

/// Removes what's at `at`, if anything is, unless it's what `stays`: a link where the package has
/// a file or a directory now, or one of those where it has another.
fn make_way(at: &Path, stays: impl Fn(&fs::Metadata) -> bool) -> io::Result<()> {
    match fs::symlink_metadata(at) {
        Ok(there) if stays(&there) => Ok(()),
        Ok(there) if there.is_dir() => fs::remove_dir_all(at),
        Ok(_) => fs::remove_file(at),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Writes `text` to `path` in `copy`, which is the copy's alone from then on ([`own`]); one that
/// holds it already isn't written again, and no other is in the second a build ended in
/// ([`second`]).
pub fn write(copy: &Path, path: &Path, text: &str) -> io::Result<()> {
    own(copy, path)?;
    second::write(path, text)
}

/// Copies the file at `from` to `to`, its bytes and whether it can be run: a build runs the
/// project's own scripts from the copy.
fn copy_file(from: &Path, to: &Path, copied: &mut Copied) -> io::Result<()> {
    let bytes = make_way(to, fs::Metadata::is_file).and_then(|()| fs::read(from))?;
    let same = fs::read(to).is_ok_and(|existing| existing == bytes);
    if !same {
        fs::write(to, bytes)?;
    }
    if run_as(from, to)? || !same {
        copied.written += 1;
    } else {
        copied.unchanged += 1;
    }
    Ok(())
}

/// Lets `to` be run by those who can run `from`, and by no others; whether that changed it. The
/// rest of its mode is the copy's own, so a file nobody can write in the project can be written
/// here.
#[cfg(unix)]
fn run_as(from: &Path, to: &Path) -> io::Result<bool> {
    use std::os::unix::fs::PermissionsExt as _;
    const RUN: u32 = 0o111;
    let mode = |path: &Path| fs::metadata(path).map(|there| there.permissions().mode());
    let (theirs, own) = (mode(from)?, mode(to)?);
    let wanted = own & !RUN | theirs & RUN;
    if wanted == own {
        return Ok(false);
    }
    fs::set_permissions(to, fs::Permissions::from_mode(wanted)).map(|()| true)
}

/// Windows runs a file by its name, not its mode.
#[cfg(windows)]
fn run_as(_from: &Path, _to: &Path) -> io::Result<bool> {
    Ok(false)
}

#[cfg(unix)]
fn link(points_to: &Path, at: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(points_to, at)
}

#[cfg(windows)]
fn link(points_to: &Path, at: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(points_to, at)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// A directory with a package in it: `Sources/A.swift`, and `Sources/B.swift`, a link to a
    /// file beside the package.
    fn package() -> (Scratch, PathBuf, PathBuf) {
        let held = Scratch::new("copying").unwrap_or_else(|e| panic!("{e}"));
        let top = fs::canonicalize(held.path()).unwrap_or_else(|e| panic!("{e}"));
        let from = top.join("package");
        done(fs::create_dir_all(from.join("Sources")));
        done(fs::write(from.join("Sources/A.swift"), "a"));
        done(fs::write(top.join("B.swift"), "b"));
        done(link(
            Path::new("../../B.swift"),
            &from.join("Sources/B.swift"),
        ));
        (held, from, top.join("copy"))
    }

    fn done(result: io::Result<()>) {
        result.unwrap_or_else(|error| panic!("{error}"));
    }

    fn copy(from: &Path, to: &Path) -> Copied {
        copy_package(from, to).unwrap_or_else(|error| panic!("{error}"))
    }

    fn text(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn a_link_out_of_the_package_is_whole_and_copied_once() {
        let (_held, from, to) = package();
        assert_eq!(copy(&from, &to).written, 2);
        let link = to.join("Sources/B.swift");
        let points_to = fs::read_link(&link).unwrap_or_else(|error| panic!("{error}"));
        assert!(points_to.is_absolute(), "{}", points_to.display());
        assert_eq!(text(&link), "b");
        let again = copy(&from, &to);
        assert_eq!((again.written, again.unchanged), (0, 2));
        done(fs::remove_file(from.join("Sources/B.swift")));
        done(self::link(
            Path::new("A.swift"),
            &from.join("Sources/B.swift"),
        ));
        assert_eq!(copy(&from, &to).written, 1);
        assert_eq!(text(&link), "a");
    }

    /// A build phase runs the project's scripts from the copy, so one that can be run there can be
    /// here; and one copied before this, or whose mode alone changed, is put right.
    #[test]
    fn a_script_can_be_run_in_the_copy_as_in_the_package() {
        use std::os::unix::fs::PermissionsExt as _;
        let (_held, from, to) = package();
        let (script, copied) = (from.join("build.sh"), to.join("build.sh"));
        let run_by =
            |path: &Path| fs::metadata(path).map_or(0, |there| there.permissions().mode() & 0o111);
        let mode = |mode| {
            done(fs::set_permissions(
                &script,
                fs::Permissions::from_mode(mode),
            ))
        };
        done(fs::write(&script, "#!/bin/sh\n"));
        mode(0o755);
        copy(&from, &to);
        assert_eq!(run_by(&copied), 0o111);
        assert_eq!(run_by(&to.join("Sources/A.swift")), 0);
        assert_eq!(copy(&from, &to).written, 0);
        mode(0o444);
        assert_eq!(copy(&from, &to).written, 1);
        assert_eq!(run_by(&copied), 0);
        mode(0o744);
        assert_eq!(copy(&from, &to).written, 1);
        assert_eq!(run_by(&copied), 0o100);
        // Read-only in the package, and still the copy's to write.
        mode(0o555);
        copy(&from, &to);
        done(fs::write(&copied, "changed by a mutant"));
        copy(&from, &to);
        assert_eq!(text(&copied), "#!/bin/sh\n");
    }

    /// The copy follows the package when a file, a link or a directory in it becomes another.
    #[test]
    fn what_changes_its_kind_is_copied_as_it_is_now() {
        let (_held, from, to) = package();
        copy(&from, &to);
        let (a, b) = (from.join("Sources/A.swift"), from.join("Sources/B.swift"));
        done(fs::remove_file(&a));
        done(fs::create_dir(&a));
        done(fs::write(a.join("In.swift"), "in"));
        done(fs::remove_file(&b));
        done(fs::write(&b, "own"));
        copy(&from, &to);
        assert_eq!(text(&to.join("Sources/A.swift/In.swift")), "in");
        assert_eq!(text(&to.join("Sources/B.swift")), "own");
        assert_eq!(text(&from.join("../B.swift")), "b");
        done(fs::remove_dir_all(&a));
        done(link(Path::new("B.swift"), &a));
        copy(&from, &to);
        assert_eq!(
            fs::read_link(to.join("Sources/A.swift")).ok(),
            Some(PathBuf::from("B.swift"))
        );
        done(fs::remove_file(&a));
        done(fs::create_dir(&a));
        copy(&from, &to);
        assert!(to.join("Sources/A.swift").is_dir());
        done(fs::remove_dir(&a));
        done(fs::write(&a, "a"));
        copy(&from, &to);
        assert_eq!(text(&to.join("Sources/A.swift")), "a");
    }

    /// Only the package's own `.build` and `.git` are left out, not a directory of its code's by
    /// the same name.
    #[test]
    fn a_build_directory_is_left_out_at_the_top_alone() {
        let (_held, from, to) = package();
        for directory in [".build", "Sources/.build"] {
            done(fs::create_dir(from.join(directory)));
            done(fs::write(from.join(directory).join("F"), "f"));
        }
        copy(&from, &to);
        assert!(!to.join(".build").exists());
        assert!(to.join("Sources/.build/F").is_file());
    }

    #[test]
    fn what_cant_be_copied_is_an_error() {
        let (held, from, to) = package();
        assert!(copy_package(&held.path().join("none"), &to).is_err());
        let file = from.join("Sources/A.swift");
        assert!(copy_package(&from, &file.join("copy")).is_err());
        assert!(copy_package(&file, &to).is_err());
        let mut under_way = Copy {
            copied: Copied::default(),
            written: &[],
            mutated: &[],
            package: from.clone(),
        };
        assert!(under_way.link(&file, &to.join("A.swift")).is_err());
        let link = from.join("Sources/B.swift");
        assert!(under_way.link(&link, &to.join("none/B.swift")).is_err());
        assert!(copy_file(&from.join("none"), &to, &mut Copied::default()).is_err());
        assert!(make_way(&file.join("under"), |_| false).is_err());
        assert!(make_way(&from.join("none"), |_| false).is_ok());
    }

    #[test]
    fn only_a_path_in_the_copy_is_made_its_own() {
        let (_held, from, to) = package();
        copy(&from, &to);
        done(own(&to, &to.join("Sources/B.swift")));
        done(fs::write(to.join("Sources/B.swift"), "changed"));
        assert_eq!(text(&from.join("Sources/B.swift")), "b");
        assert!(own(&to, &from.join("Sources/A.swift")).is_err());
        assert!(own(Path::new(""), Path::new("../A.swift")).is_err());
        // Neither a file nor a directory, so there's nothing to copy.
        let null = to.join("null");
        done(link(Path::new("/dev/null"), &null));
        assert!(own(&to, &null).is_err());
        let nowhere = to.join("nowhere");
        done(link(Path::new("none"), &nowhere));
        done(own(&to, &nowhere));
        assert!(fs::symlink_metadata(&nowhere).is_err());
        assert!(unlink(&nowhere).is_err());
        let directory = to.join("directory");
        done(link(&from.join("Sources"), &directory));
        done(own(&to, &directory.join("A.swift")));
        assert_eq!(text(&directory.join("A.swift")), "a");
        assert!(!fs::symlink_metadata(&directory).is_ok_and(|there| there.is_symlink()));
        assert!(directory.join("B.swift").is_symlink());
    }
}
