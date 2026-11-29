//! An Xcode project or workspace as the edition's project: the scheme a run uses, the targets its
//! tests test, and those targets' Swift files, which the site finder mutates. Read on any
//! platform; building it and running its tests is the Mac's.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mutastic_core::failure::{Code, Failure};
use mutastic_core::project::{Project, slashed};

use crate::project::package;
use crate::project::xcode::pbxproj::Platform;
use crate::project::xcode::{self, Unchosen, Xcode};
use crate::run::edition::{Package, Swift};

static SCHEME: OnceLock<String> = OnceLock::new();

/// Keeps `--scheme`'s value for the whole process: one command runs in it, and the core reads the
/// project with no options.
pub fn scheme(name: &str) {
    let _ = SCHEME.set(name.to_owned());
}

/// The scheme `--scheme` named, if it did.
fn asked() -> Option<&'static str> {
    SCHEME.get().map(String::as_str)
}

/// The refusals an Xcode project has that a SwiftPM package doesn't, by the names the contract
/// gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No scheme, or several, and none named.
    SchemeAmbiguous,
    /// A failed build of a project a newer Xcode saved.
    XcodeTooOld,
    /// xcodebuild ran none of the tests it was given, or couldn't run them.
    RunnerFailed,
}

impl Refusal {
    /// The core's code for it. The core is gaining the contract's own codes; until then each is
    /// the nearest the core has, here alone.
    pub fn code(self) -> Code {
        match self {
            Self::SchemeAmbiguous => Code::NoProject,
            Self::XcodeTooOld => Code::BuildFailed,
            Self::RunnerFailed => Code::Other,
        }
    }

    pub fn with(self, message: impl Into<String>) -> Failure {
        self.code().with(message)
    }
}

/// What an Xcode project adds to the edition's model of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcodeRun {
    /// The `.xcworkspace` or `.xcodeproj` opened, from the project's directory.
    pub opened: PathBuf,
    pub scheme: String,
    /// The platform its tests run on: macOS or the iOS Simulator.
    pub platform: Platform,
}

/// The Xcode project or workspace in `dir`, `workspace`, if there's one.
pub fn read(dir: &str, workspace: &Path) -> Option<Result<Project<Swift>, Failure>> {
    let opened = xcode::open(workspace)?;
    Some(read_opened(dir, workspace, &opened))
}

fn read_opened(dir: &str, workspace: &Path, opened: &Path) -> Result<Project<Swift>, Failure> {
    let read = Xcode::read(opened).map_err(|why| Code::NoProject.with(format!("{why}.")))?;
    let chosen = read
        .choose(asked())
        .map_err(|unchosen| unchosen_failure(dir, &read, &unchosen))?;
    let targets: Vec<package::Target> = read
        .tested(&chosen)
        .into_iter()
        .map(|(project, target)| {
            let directory = project.parent().unwrap_or(Path::new(""));
            let from_top = directory.strip_prefix(workspace).unwrap_or(directory);
            package::Target {
                name: target.name.clone(),
                path: from_top.to_path_buf(),
                sources: target
                    .sources
                    .files(directory)
                    .into_iter()
                    .map(|file| from_top.join(file))
                    .collect(),
            }
        })
        .filter(|target| !target.sources.is_empty())
        .collect();
    let roots = targets
        .iter()
        .flat_map(|target| target.sources.clone())
        .collect();
    let name = opened
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Project {
        given: dir.to_owned(),
        target: workspace.join(".build"),
        workspace: workspace.to_path_buf(),
        package: name,
        package_dir: PathBuf::new(),
        roots,
        ext: Package {
            targets,
            xcode: Some(XcodeRun {
                opened: opened
                    .strip_prefix(workspace)
                    .unwrap_or(opened)
                    .to_path_buf(),
                scheme: chosen.found.scheme.name.clone(),
                platform: chosen.platform,
            }),
        },
    })
}

/// Why no scheme was chosen, with the commands that choose one.
fn unchosen_failure(dir: &str, read: &Xcode, unchosen: &Unchosen) -> Failure {
    let opened = slashed(
        read.opened
            .file_name()
            .map_or(read.opened.as_path(), Path::new),
    );
    let offer = |candidates: &[String]| -> String {
        candidates
            .iter()
            .map(|name| {
                format!(
                    "\n  mutastic run {} --scheme={}",
                    mutastic_output::untrusted::shell_word(dir),
                    mutastic_output::untrusted::shell_word(name)
                )
            })
            .collect()
    };
    let message = match unchosen {
        Unchosen::None => format!(
            "no scheme in {opened} has tests for macOS or iOS, which mutastic runs: share a scheme \
             whose test action has a test target for one, in Xcode's Manage Schemes"
        ),
        Unchosen::Several { candidates } => format!(
            "{opened} has {} schemes with tests mutastic can run, and none was named: choose one \
             with --scheme{}",
            candidates.len(),
            offer(candidates)
        ),
        Unchosen::NotThere { asked, candidates } if candidates.is_empty() => {
            format!("{opened} has no scheme {asked} with tests mutastic can run, nor any other")
        }
        Unchosen::NotThere { asked, candidates } => format!(
            "{opened} has no scheme {asked} with tests mutastic can run; to run one that has:{}",
            offer(candidates)
        ),
    };
    Refusal::SchemeAmbiguous.with(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_has_one_code_until_the_core_has_its_own() {
        assert_eq!(Refusal::SchemeAmbiguous.code(), Code::NoProject);
        assert_eq!(Refusal::XcodeTooOld.code(), Code::BuildFailed);
        assert_eq!(Refusal::RunnerFailed.code(), Code::Other);
    }
}
