//! An Xcode project or workspace as the edition's project: the scheme a run uses, the targets its
//! tests test, and those targets' Swift files, which the site finder mutates. Read on any
//! platform; building it and running its tests is the Mac's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mutastic_core::failure::{Code, Failure};
use mutastic_core::project::{Project, slashed};

use crate::project::xcode::pbxproj::Platform;
use crate::project::xcode::{self, Unchosen, Xcode};
use crate::project::{conditions, package};
use crate::run::edition::{Package, Swift};

static SCHEME: OnceLock<String> = OnceLock::new();
static BUILD_SYSTEM: OnceLock<BuildSystem> = OnceLock::new();

/// Which build a project with both a `Package.swift` and an Xcode project uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildSystem {
    SwiftPm,
    Xcode,
}

/// Keeps `--build-system`'s value: `swiftpm` or `xcode`.
pub fn set_build_system(value: &str) -> Result<(), String> {
    let chosen = match value {
        "swiftpm" => BuildSystem::SwiftPm,
        "xcode" => BuildSystem::Xcode,
        other => {
            return Err(format!(
                "--build-system takes swiftpm or xcode, not {other}"
            ));
        }
    };
    let _ = BUILD_SYSTEM.set(chosen);
    Ok(())
}

/// The build a run was told to use: `--build-system`'s, or Xcode's when `--scheme` names one.
pub fn build_system() -> Option<BuildSystem> {
    BUILD_SYSTEM
        .get()
        .copied()
        .or_else(|| asked().map(|_| BuildSystem::Xcode))
}

/// Whether the Xcode project in `workspace` has a scheme with tests a run can use.
pub fn has_tests(workspace: &Path) -> bool {
    let Some(opened) = xcode::open(workspace) else {
        return false;
    };
    let Ok(read) = Xcode::read(&opened) else {
        return false;
    };
    !matches!(read.choose(None), Err(Unchosen::None))
}

/// Both a package and an Xcode project with tests, and nothing said which to use.
pub fn both(dir: &str, workspace: &Path) -> Failure {
    let opened = xcode::open(workspace)
        .and_then(|opened| Some(opened.file_name()?.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let dir = tastic_output::untrusted::shell_word(dir);
    Refusal::BothBuilds.with(format!(
        "{dir} has a SwiftPM package and an Xcode project, {opened}, both with tests: say which a \
         run uses\n  mutastic run {dir} --build-system=swiftpm\n  mutastic run {dir} \
         --build-system=xcode"
    ))
}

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
    /// A package and an Xcode project, both with tests, and neither named.
    BothBuilds,
    /// A framework only Apple's platforms have, on a platform without it.
    AppleOnly,
}

impl Refusal {
    /// The contract's code for it.
    pub fn code(self) -> Code {
        match self {
            Self::SchemeAmbiguous => Code::SchemeAmbiguous,
            Self::XcodeTooOld => Code::XcodeTooOld,
            Self::RunnerFailed => Code::RunnerFailed,
            Self::BothBuilds => Code::BothEditions,
            Self::AppleOnly => Code::AppleOnlyOnLinux,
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
    /// The module each mutated target is, by the target's name: what a probe imports.
    pub modules: Vec<(String, String)>,
    /// The Swift files its tested targets list from outside the project's directory, which get no
    /// mutants, each from that directory.
    pub outside: Vec<PathBuf>,
}

impl XcodeRun {
    /// The module the target `name` is, as `import` names it.
    pub fn module(&self, name: &str) -> String {
        self.modules
            .iter()
            .find(|(target, _)| target == name)
            .map_or_else(|| name.to_owned(), |(_, module)| module.clone())
    }
}

/// The Xcode project or workspace in `dir`, `workspace`, if there's one. Its workspace is kept by
/// its whole path: the tests run in a directory of xcodebuild's, not mutastic's, so a path they're
/// given from `.`, where the coverage pass's records go, would be written somewhere else, or not at
/// all, and every mutant read as one no test reaches.
pub fn read(dir: &str, workspace: &Path) -> Option<Result<Project<Swift>, Failure>> {
    let workspace = std::path::absolute(workspace).unwrap_or_else(|_| workspace.to_path_buf());
    let opened = xcode::open(&workspace)?;
    Some(read_opened(dir, &workspace, &opened))
}

fn read_opened(dir: &str, workspace: &Path, opened: &Path) -> Result<Project<Swift>, Failure> {
    let read = Xcode::read(opened).map_err(|why| Code::NoProject.with(format!("{why}.")))?;
    let chosen = read
        .choose(asked())
        .map_err(|unchosen| unchosen_failure(dir, &read, &unchosen))?;
    let tested = read.tested(&chosen);
    let modules = tested
        .iter()
        .map(|(_, target)| (target.name.clone(), target.module.clone()))
        .collect();
    let conditions = conditions_of(&tested, chosen.platform);
    let outside = outside(workspace, &tested);
    let targets: Vec<package::Target> = tested
        .into_iter()
        .map(|(project, target)| as_target(workspace, project, target, Vec::new()))
        .filter(|target| !target.sources.is_empty())
        .collect();
    let tests = test_targets(workspace, &read, &chosen);
    let roots: Vec<PathBuf> = targets
        .iter()
        .flat_map(|target| target.sources.clone())
        .collect();
    if let (true, Some(first)) = (roots.is_empty(), outside.first()) {
        return Err(all_outside(dir, first));
    }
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
            conditions,
            test_names: Vec::new(),
            targets,
            tests,
            xcode: Some(XcodeRun {
                opened: opened
                    .strip_prefix(workspace)
                    .unwrap_or(opened)
                    .to_path_buf(),
                scheme: chosen.found.scheme.name.clone(),
                platform: chosen.platform,
                modules,
                outside,
            }),
        },
    })
}

/// The conditions each target in `tested` is built with on `platform`, by its name.
fn conditions_of(
    tested: &[(&Path, &xcode::pbxproj::Target)],
    platform: Platform,
) -> BTreeMap<String, conditions::Conditions> {
    let names: Vec<String> = tested
        .iter()
        .map(|(_, target)| target.module.clone())
        .collect();
    let words = crate::build::args::words();
    tested
        .iter()
        .map(|(_, target)| {
            let built = conditions::of_xcode(target, platform, &names, words);
            (target.name.clone(), built)
        })
        .collect()
}

/// The Swift files of the targets in `tested` that aren't in `workspace`, each from there.
fn outside(workspace: &Path, tested: &[(&Path, &xcode::pbxproj::Target)]) -> Vec<PathBuf> {
    let top = xcode::normal(workspace);
    let mut files: Vec<PathBuf> = tested
        .iter()
        .flat_map(|(project, target)| {
            let directory = project.parent().unwrap_or(Path::new(""));
            let files = target.sources.files(directory).into_iter();
            files.map(|file| xcode::normal(&directory.join(file)))
        })
        .filter(|file| !file.starts_with(&top))
        .map(|file| from(&top, &file))
        .collect();
    files.sort();
    files.dedup();
    files
}

/// `file` as a path from `top`, both whole: `../Shared/Fee.swift`.
fn from(top: &Path, file: &Path) -> PathBuf {
    let shared = top
        .components()
        .zip(file.components())
        .take_while(|(ours, its)| ours == its)
        .count();
    let up = top.components().skip(shared).map(|_| "..".as_ref());
    up.chain(file.components().skip(shared).map(|part| part.as_os_str()))
        .collect()
}

/// Nothing to mutate, as all the tests test is outside `dir`, `first` among it.
fn all_outside(dir: &str, first: &Path) -> Failure {
    let dir = shown(dir);
    Code::NoProject.with(format!(
        "all the code these tests test is outside {dir}, {} for one, and mutastic only changes \
         its own copy of {dir}: run it in the directory of the project that code is in.",
        slashed(first)
    ))
}

/// `dir` as a sentence names it.
fn shown(dir: &str) -> &str {
    if dir == "." { "this directory" } else { dir }
}

/// What a run says of the files an Xcode project's tested targets list from outside it.
pub fn note(project: &Project<Swift>) -> Option<String> {
    let outside = &project.ext.xcode.as_ref()?.outside;
    let first = slashed(outside.first()?);
    let files = match outside.len() {
        1 => format!("{first} is"),
        count => format!("{count} files, {first} for one, are"),
    };
    Some(format!(
        "note: {files} outside {}, so no mutant is made there",
        shown(&project.given)
    ))
}

/// The project's `target`, in `project`, as the edition's: its Swift files from the workspace's
/// top, `workspace`. One it lists from outside there, `../Shared/Fee.swift`, isn't the project's
/// to mutate: the copy hasn't got it.
fn as_target(
    workspace: &Path,
    project: &Path,
    target: &xcode::pbxproj::Target,
    depends_on: Vec<String>,
) -> package::Target {
    let directory = project.parent().unwrap_or(Path::new(""));
    let from_top = directory.strip_prefix(workspace).unwrap_or(directory);
    let top = xcode::normal(workspace);
    package::Target {
        name: target.name.clone(),
        path: from_top.to_path_buf(),
        sources: target
            .sources
            .files(directory)
            .into_iter()
            .filter_map(|file| {
                let whole = xcode::normal(&directory.join(file));
                Some(whole.strip_prefix(&top).ok()?.to_path_buf())
            })
            .collect(),
        depends_on,
    }
}

/// The test targets `chosen` runs that a project here holds, each depending on the target it
/// tests, by name: where a probe and a suggested test go.
fn test_targets(
    workspace: &Path,
    read: &Xcode,
    chosen: &xcode::Chosen<'_>,
) -> Vec<package::Target> {
    read.tests(chosen.found, None)
        .into_iter()
        .filter_map(|tests| match tests.holder {
            xcode::Holder::Project { project, target } => {
                let tested = read
                    .projects
                    .get(project)?
                    .target(target.tests.as_deref()?)?;
                Some(as_target(
                    workspace,
                    project,
                    target,
                    vec![tested.name.clone()],
                ))
            }
            xcode::Holder::Package { .. } => None,
        })
        .filter(|target| !target.sources.is_empty())
        .collect()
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
                    tastic_output::untrusted::shell_word(dir),
                    tastic_output::untrusted::shell_word(name)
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

    fn fixture(name: &str) -> Project<Swift> {
        let xcode = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/xcode");
        read(".", &xcode.join(name))
            .unwrap_or_else(|| panic!("no project"))
            .unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The files an Xcode project's target lists from outside it are named, and the rest are its
    /// own, with the conditions they're built with.
    #[test]
    fn what_a_target_lists_from_outside_is_said() {
        let mut project = fixture("outside/App");
        let built = &project.ext.conditions["Kit"];
        assert!(built.arguments.contains(&"-DDEBUG".to_owned()));
        assert_eq!(project.roots, [PathBuf::from("Sources/Fee.swift")]);
        let outside = |project: &mut Project<Swift>, files: &[&str]| {
            if let Some(xcode) = &mut project.ext.xcode {
                xcode.outside = files.iter().map(PathBuf::from).collect();
            }
        };
        assert_eq!(
            note(&project).as_deref(),
            Some(
                "note: ../Loose/Loose.swift is outside this directory, so no mutant is made there"
            )
        );
        assert_eq!(
            <Swift as mutastic_core::command::Commanding>::note(&project),
            note(&project)
        );
        project.given = "App".to_owned();
        outside(&mut project, &["../A.swift", "../B.swift"]);
        assert_eq!(
            note(&project).as_deref(),
            Some("note: 2 files, ../A.swift for one, are outside App, so no mutant is made there")
        );
        outside(&mut project, &[]);
        assert_eq!(note(&project), None);
        project.ext.xcode = None;
        assert_eq!(note(&project), None);
    }

    #[test]
    fn the_files_outside_are_in_order_and_each_once() {
        let target = |listed: &[&str]| xcode::pbxproj::Target {
            id: String::new(),
            name: "Kit".to_owned(),
            module: "Kit".to_owned(),
            kind: xcode::pbxproj::Kind::App,
            platforms: std::collections::BTreeSet::new(),
            deployment: BTreeMap::new(),
            swift_version: None,
            compilation_conditions: String::new(),
            default_isolation: String::new(),
            other_swift_flags: String::new(),
            tests: None,
            products: Vec::new(),
            sources: xcode::pbxproj::Sources {
                listed: listed.iter().map(PathBuf::from).collect(),
                ..xcode::pbxproj::Sources::default()
            },
        };
        let project = Path::new("/work/App/App.xcodeproj");
        let (one, two) = (
            target(&["../Shared/B.swift", "Own.swift", "../Shared/A.swift"]),
            target(&["../Shared/B.swift"]),
        );
        assert_eq!(
            outside(Path::new("/work/App"), &[(project, &one), (project, &two)]),
            [
                PathBuf::from("../Shared/A.swift"),
                PathBuf::from("../Shared/B.swift")
            ]
        );
    }

    #[test]
    fn a_file_outside_is_named_from_the_top() {
        let top = Path::new("/work/App");
        for (file, named) in [
            ("/work/Shared/A.swift", "../Shared/A.swift"),
            ("/elsewhere/A.swift", "../../elsewhere/A.swift"),
        ] {
            assert_eq!(from(top, Path::new(file)), Path::new(named));
        }
    }

    /// Each refusal is the contract's own code, and the Xcode ones are among the codes the core
    /// lists as Xcode's.
    #[test]
    fn each_refusal_has_the_contracts_code() {
        assert_eq!(Refusal::SchemeAmbiguous.code(), Code::SchemeAmbiguous);
        assert_eq!(Refusal::XcodeTooOld.code(), Code::XcodeTooOld);
        assert_eq!(Refusal::RunnerFailed.code(), Code::RunnerFailed);
        assert_eq!(Refusal::BothBuilds.code(), Code::BothEditions);
        assert_eq!(Refusal::AppleOnly.code(), Code::AppleOnlyOnLinux);
        for xcode in [
            Refusal::SchemeAmbiguous,
            Refusal::XcodeTooOld,
            Refusal::RunnerFailed,
            Refusal::AppleOnly,
        ] {
            assert!(Code::XCODE.contains(&xcode.code()), "{xcode:?}");
        }
    }
}
