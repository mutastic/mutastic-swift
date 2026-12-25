//! An Xcode project or workspace, read from its files on any platform: the targets and test
//! targets in each `project.pbxproj`, the shared schemes, a workspace's projects, and the test
//! plans a scheme names. Running `xcodebuild` is `crate::xcode`'s, which needs a Mac.

pub mod outside;
pub mod pbxproj;
pub mod plan;
pub mod plist;
pub mod scheme;
pub mod workspace;
pub mod xcconfig;
pub mod xml;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use pbxproj::{Project, Target, XcodeVersion};
use plan::Plan;
use scheme::{Reference, Scheme};

/// The workspace or project in `dir`: a workspace first, as Xcode opens one over the projects in
/// it, and never the one Xcode keeps inside each `.xcodeproj`.
pub fn open(dir: &Path) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    entries.sort();
    let with = |extension: &str| {
        entries
            .iter()
            .find(|path| path.extension().is_some_and(|e| e == extension))
            .cloned()
    };
    with("xcworkspace").or_else(|| with("xcodeproj"))
}

/// A scheme, and the directory its container is in, where its `container:` paths start.
#[derive(Debug, Clone)]
pub struct Found {
    pub scheme: Scheme,
    pub from: PathBuf,
}

/// What a workspace or project holds.
#[derive(Debug, Clone)]
pub struct Xcode {
    /// The `.xcworkspace` or `.xcodeproj` opened.
    pub opened: PathBuf,
    /// Each project, by its `.xcodeproj`.
    pub projects: BTreeMap<PathBuf, Project>,
    /// The shared schemes, by name, in order.
    pub schemes: Vec<Found>,
    /// Each test plan a scheme names, by its file.
    pub plans: BTreeMap<PathBuf, Plan>,
}

/// Where a test target a scheme runs is: in one of the projects, or in a local SwiftPM package,
/// which a scheme or plan names by its directory, and the target by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder<'a> {
    Project {
        /// Its `.xcodeproj`.
        project: &'a Path,
        target: &'a Target,
    },
    Package {
        /// The package's directory, with its `Package.swift`.
        directory: PathBuf,
    },
}

/// A test target a scheme runs, with the tests it leaves out or the only ones it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tests<'a> {
    pub name: &'a str,
    pub holder: Holder<'a>,
    pub skipped: &'a [String],
    pub selected: &'a [String],
}

impl Xcode {
    /// The workspace or project at `opened`: its projects, their shared schemes and the
    /// workspace's, and the test plans those name. A file that isn't what it should be is named
    /// with why.
    pub fn read(opened: &Path) -> Result<Self, String> {
        let is_workspace = opened.extension().is_some_and(|e| e == "xcworkspace");
        let project_paths = if is_workspace {
            let contents = opened.join("contents.xcworkspacedata");
            let text = read(&contents)?;
            workspace::projects(opened, &text).map_err(|why| named(&contents, &why))?
        } else {
            vec![opened.to_path_buf()]
        };
        let mut projects = BTreeMap::new();
        let mut schemes = Vec::new();
        for path in project_paths {
            let file = path.join("project.pbxproj");
            let Ok(text) = std::fs::read_to_string(&file) else {
                // A workspace may name a project the checkout doesn't have.
                continue;
            };
            let directory = path.parent().unwrap_or(Path::new("")).to_path_buf();
            let configuration =
                |relative: &Path| std::fs::read_to_string(directory.join(relative)).ok();
            let project = Project::read(&text, &configuration).map_err(|why| named(&file, &why))?;
            schemes.extend(shared_schemes(&path)?);
            projects.insert(normal(&path), project);
        }
        if is_workspace {
            schemes.extend(shared_schemes(opened)?);
        }
        let plans = plans(&schemes)?;
        Ok(Self {
            opened: opened.to_path_buf(),
            projects,
            schemes,
            plans,
        })
    }

    /// The scheme called `name`.
    pub fn scheme(&self, name: &str) -> Option<&Found> {
        self.schemes.iter().find(|found| found.scheme.name == name)
    }

    /// The test targets `found` runs: those of the plan `plan` when it's named (`-testPlan`),
    /// else of its default plan, else its testables not skipped. A target no project here holds
    /// is left out.
    pub fn tests<'a>(&'a self, found: &'a Found, plan: Option<&str>) -> Vec<Tests<'a>> {
        let chosen = match plan {
            Some(name) => found.scheme.plans.iter().find(|reference| {
                Path::new(&reference.reference)
                    .file_stem()
                    .is_some_and(|stem| stem == name)
            }),
            None => found.scheme.default_plan(),
        };
        let from_plan = chosen
            .and_then(|reference| contained(&found.from, &reference.reference))
            .and_then(|file| self.plans.get(&file));
        if let Some(plan) = from_plan {
            return plan
                .targets
                .iter()
                .filter(|entry| entry.enabled)
                .filter_map(|entry| {
                    Some(Tests {
                        name: &entry.target.name,
                        holder: self.holder(&found.from, &entry.target)?,
                        skipped: &entry.skipped_tests,
                        selected: &entry.selected_tests,
                    })
                })
                .collect();
        }
        found
            .scheme
            .testables
            .iter()
            .filter(|testable| !testable.skipped)
            .filter_map(|testable| {
                Some(Tests {
                    name: &testable.target.name,
                    holder: self.holder(&found.from, &testable.target)?,
                    skipped: &testable.skipped_tests,
                    selected: &testable.selected_tests,
                })
            })
            .collect()
    }

    /// Where the test target `reference` names is: a project's target, or a package's, when its
    /// container is a directory rather than a project. `None` for one in neither.
    fn holder(&self, from: &Path, reference: &Reference) -> Option<Holder<'_>> {
        if let Some((project, target)) = self.target(from, reference) {
            return Some(Holder::Project { project, target });
        }
        let directory = contained(from, &reference.container)?;
        let is_project = directory
            .extension()
            .is_some_and(|extension| extension == "xcodeproj" || extension == "xcworkspace");
        (!is_project).then_some(Holder::Package { directory })
    }

    /// The target `reference` names, from a scheme or plan whose container is in `from`: in the
    /// project it names, else in any project here that has its id.
    pub fn target(&self, from: &Path, reference: &Reference) -> Option<(&Path, &Target)> {
        let named = contained(from, &reference.container);
        let in_named = named.as_ref().and_then(|path| {
            let (path, project) = self.projects.get_key_value(path)?;
            Some((path.as_path(), project.target(&reference.id)?))
        });
        in_named.or_else(|| {
            self.projects
                .iter()
                .find_map(|(path, project)| Some((path.as_path(), project.target(&reference.id)?)))
        })
    }

    /// The newest Xcode that saved the projects or `found`: what an older Xcode may not build.
    pub fn saved_by(&self, found: &Found) -> Option<XcodeVersion> {
        self.projects
            .values()
            .filter_map(|project| project.last_upgrade)
            .chain(found.scheme.last_upgrade)
            .max()
    }
}

/// The scheme a run uses, and the platform its tests run on.
#[derive(Debug, Clone)]
pub struct Chosen<'a> {
    pub found: &'a Found,
    pub platform: pbxproj::Platform,
}

/// Why no scheme could be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unchosen {
    /// `--scheme` named one there isn't, or one with no tests a run can use.
    NotThere {
        asked: String,
        candidates: Vec<String>,
    },
    /// No scheme has tests for macOS or iOS.
    None,
    /// More than one has, and none was named.
    Several { candidates: Vec<String> },
}

impl Xcode {
    /// The scheme `asked` names, or else the only one with tests mutastic can run: test targets in
    /// a project for macOS or iOS. macOS is its platform when its tests run on both.
    pub fn choose(&self, asked: Option<&str>) -> Result<Chosen<'_>, Unchosen> {
        let usable: Vec<Chosen<'_>> = self
            .schemes
            .iter()
            .filter_map(|found| {
                let platform = self.platform(found)?;
                Some(Chosen { found, platform })
            })
            .collect();
        let candidates = || {
            usable
                .iter()
                .map(|chosen| chosen.found.scheme.name.clone())
                .collect::<Vec<_>>()
        };
        if let Some(asked) = asked {
            return usable
                .iter()
                .find(|chosen| chosen.found.scheme.name == asked)
                .cloned()
                .ok_or_else(|| Unchosen::NotThere {
                    asked: asked.to_owned(),
                    candidates: candidates(),
                });
        }
        match usable.as_slice() {
            [] => Err(Unchosen::None),
            [only] => Ok(only.clone()),
            _ => Err(Unchosen::Several {
                candidates: candidates(),
            }),
        }
    }

    /// The platform `found`'s tests run on: macOS where any of its test targets is for it, else
    /// iOS, else none.
    fn platform(&self, found: &Found) -> Option<pbxproj::Platform> {
        let platforms: Vec<pbxproj::Platform> = self
            .tests(found, None)
            .iter()
            .filter_map(|tests| match &tests.holder {
                Holder::Project { target, .. } => Some(target.platforms.iter().copied()),
                Holder::Package { .. } => None,
            })
            .flatten()
            .filter(|platform| platform.runs_tests())
            .collect();
        [pbxproj::Platform::MacOs, pbxproj::Platform::Ios]
            .into_iter()
            .find(|platform| platforms.contains(platform))
    }

    /// The targets `chosen`'s tests test, each with its project's `.xcodeproj`: what a run
    /// mutates.
    pub fn tested<'a>(&'a self, chosen: &Chosen<'a>) -> Vec<(&'a Path, &'a Target)> {
        let mut seen = std::collections::BTreeSet::new();
        self.tests(chosen.found, None)
            .into_iter()
            .filter_map(|tests| match tests.holder {
                Holder::Project { project, target } => {
                    let tested = target.tests.as_deref()?;
                    let under_test = self.projects.get(project)?.target(tested)?;
                    Some((project, under_test))
                }
                Holder::Package { .. } => None,
            })
            .filter(|(project, target)| seen.insert((project.to_path_buf(), target.id.clone())))
            .collect()
    }
}

/// Why a failed build is the Xcode's age, when it is: the project was saved by a newer Xcode than
/// the one that failed to build it (the survey's A5, where Rectangle, saved by Xcode 27, fails in
/// 26.6's `actool` with nothing that says so). Only for a build that failed: an older Xcode often
/// builds a newer project.
pub fn too_old(saved: Option<XcodeVersion>, installed: XcodeVersion) -> Option<String> {
    let saved = saved.filter(|saved| *saved > installed)?;
    Some(format!(
        "the build failed, and the project was saved by Xcode {saved}, newer than this Mac's \
         Xcode {installed}: build it with Xcode {saved} or later, then run mutastic again"
    ))
}

/// Each test plan `schemes` name that's there, by its file.
fn plans(schemes: &[Found]) -> Result<BTreeMap<PathBuf, Plan>, String> {
    let mut plans = BTreeMap::new();
    let files = schemes.iter().flat_map(|found| {
        found
            .scheme
            .plans
            .iter()
            .filter_map(|reference| contained(&found.from, &reference.reference))
    });
    for file in files {
        if plans.contains_key(&file) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let plan = Plan::read(&text).map_err(|why| named(&file, &why))?;
        plans.insert(file, plan);
    }
    Ok(plans)
}

/// The shared schemes in `container`'s `xcshareddata/xcschemes`, by name.
fn shared_schemes(container: &Path) -> Result<Vec<Found>, String> {
    let directory = container.join("xcshareddata").join("xcschemes");
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "xcscheme"))
        .collect();
    files.sort();
    let from = container.parent().unwrap_or(Path::new("")).to_path_buf();
    files
        .iter()
        .map(|file| {
            let name = file
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            let text = read(file)?;
            let scheme = Scheme::read(&name, &text).map_err(|why| named(file, &why))?;
            Ok(Found {
                scheme,
                from: from.clone(),
            })
        })
        .collect()
}

/// Where `container:A/B.xctestplan` points, from `from`.
fn contained(from: &Path, reference: &str) -> Option<PathBuf> {
    let path = reference.strip_prefix("container:")?;
    Some(normal(&from.join(path)))
}

/// `path` without its `.` and with each `..` taken back, as the file system would read it.
pub(crate) fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn read(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
}

fn named(file: &Path, why: &str) -> String {
    format!("{} isn't what Xcode writes: {why}", file.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_xcode_is_named_only_when_its_the_newer_one() {
        let v = |major, minor| XcodeVersion {
            major,
            minor,
            patch: 0,
        };
        assert_eq!(
            too_old(Some(v(27, 0)), v(26, 6)).as_deref(),
            Some(
                "the build failed, and the project was saved by Xcode 27.0, newer than this \
                 Mac's Xcode 26.6: build it with Xcode 27.0 or later, then run mutastic again"
            )
        );
        assert_eq!(too_old(Some(v(26, 6)), v(26, 6)), None);
        assert_eq!(too_old(Some(v(16, 4)), v(26, 6)), None);
        assert_eq!(too_old(None, v(26, 6)), None);
    }

    #[test]
    fn a_containers_path_is_read_as_the_file_system_would() {
        assert_eq!(
            contained(Path::new("a/b"), "container:../c/./D.xctestplan"),
            Some(PathBuf::from("a/c/D.xctestplan"))
        );
        assert_eq!(contained(Path::new("a"), "group:x"), None);
    }
}
