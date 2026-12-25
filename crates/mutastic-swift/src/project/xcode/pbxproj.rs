//! A project's `project.pbxproj`, read for what a run needs of it: its targets, which of them are
//! tests and what they test, their platforms, deployment targets and Swift version, the packages
//! it depends on, and the Xcode that last saved it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use super::plist::{self, Value};
use super::xcconfig;

/// What Xcode builds a target for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Platform {
    MacOs,
    Ios,
    TvOs,
    WatchOs,
    VisionOs,
}

impl Platform {
    /// The platform an SDK's or a supported platform's name stands for: `iphonesimulator` is iOS.
    pub fn of_sdk(name: &str) -> Option<Self> {
        match name {
            "macosx" => Some(Self::MacOs),
            "iphoneos" | "iphonesimulator" => Some(Self::Ios),
            "appletvos" | "appletvsimulator" => Some(Self::TvOs),
            "watchos" | "watchsimulator" => Some(Self::WatchOs),
            "xros" | "xrsimulator" => Some(Self::VisionOs),
            _ => None,
        }
    }

    /// The build setting that holds the oldest OS a target runs on.
    pub fn deployment_setting(self) -> &'static str {
        match self {
            Self::MacOs => "MACOSX_DEPLOYMENT_TARGET",
            Self::Ios => "IPHONEOS_DEPLOYMENT_TARGET",
            Self::TvOs => "TVOS_DEPLOYMENT_TARGET",
            Self::WatchOs => "WATCHOS_DEPLOYMENT_TARGET",
            Self::VisionOs => "XROS_DEPLOYMENT_TARGET",
        }
    }

    /// Whether mutastic runs tests on it: macOS, and iOS in the simulator.
    pub fn runs_tests(self) -> bool {
        matches!(self, Self::MacOs | Self::Ios)
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::MacOs => "macOS",
            Self::Ios => "iOS",
            Self::TvOs => "tvOS",
            Self::WatchOs => "watchOS",
            Self::VisionOs => "visionOS",
        })
    }
}

/// What a target makes, from its product type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    App,
    Framework,
    Library,
    UnitTests,
    UiTests,
    /// An extension, a tool, a bundle, an aggregate: built, never tested on its own.
    Other(String),
}

impl Kind {
    fn of(product_type: &str) -> Self {
        let kind = product_type
            .strip_prefix("com.apple.product-type.")
            .unwrap_or(product_type);
        match kind {
            "application" | "application.watchapp2" | "application.on-demand-install-capable" => {
                Self::App
            }
            "framework" | "framework.static" => Self::Framework,
            "library.static" | "library.dynamic" => Self::Library,
            "bundle.unit-test" => Self::UnitTests,
            "bundle.ui-testing" => Self::UiTests,
            other => Self::Other(other.to_owned()),
        }
    }

    /// Whether the target holds tests.
    pub fn is_tests(&self) -> bool {
        matches!(self, Self::UnitTests | Self::UiTests)
    }
}

/// A version of Xcode, as `LastUpgradeCheck` writes it (`2700` is 27.0, `1640` is 16.4) and
/// `xcodebuild -version` says it (`Xcode 26.6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct XcodeVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl XcodeVersion {
    /// `2700`'s version: the hundreds and up are the major, then a digit each.
    pub fn of_upgrade_check(written: &str) -> Option<Self> {
        let number: u32 = written.trim().parse().ok()?;
        Some(Self {
            major: number / 100,
            minor: number % 100 / 10,
            patch: number % 10,
        })
    }

    /// The version in `xcodebuild -version`'s first line, `Xcode 26.6` or `Xcode 16.4.1`.
    pub fn of_xcodebuild(said: &str) -> Option<Self> {
        let line = said.lines().next()?;
        let version = line.strip_prefix("Xcode ")?.trim();
        let mut parts = version.split('.').map(|part| part.parse::<u32>().ok());
        Some(Self {
            major: parts.next()??,
            minor: parts.next().flatten().unwrap_or(0),
            patch: parts.next().flatten().unwrap_or(0),
        })
    }
}

impl fmt::Display for XcodeVersion {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}.{}", self.major, self.minor)?;
        if self.patch > 0 {
            write!(out, ".{}", self.patch)?;
        }
        Ok(())
    }
}

/// A package the project depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Package {
    /// Fetched: its repository.
    Remote { url: String },
    /// In the checkout: its directory, from the project's.
    Local { path: String },
}

/// A target, as a run needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Its id in the project, the `BlueprintIdentifier` a scheme names it by.
    pub id: String,
    pub name: String,
    /// The module its Swift code is, as `import` names it: `PRODUCT_MODULE_NAME`, else its
    /// product's name, else its own, as an identifier.
    pub module: String,
    pub kind: Kind,
    /// The platforms it builds for.
    pub platforms: BTreeSet<Platform>,
    /// The oldest OS of each platform it runs on, where it says.
    pub deployment: BTreeMap<Platform, String>,
    /// `SWIFT_VERSION`: the language mode, `5.0` or `6.0`.
    pub swift_version: Option<String>,
    /// `SWIFT_ACTIVE_COMPILATION_CONDITIONS`, the names its `#if`s find set, and
    /// `OTHER_SWIFT_FLAGS`, which may set more, each as its Debug configuration has it.
    pub compilation_conditions: String,
    pub other_swift_flags: String,
    /// `SWIFT_DEFAULT_ACTOR_ISOLATION`: `MainActor`, as Xcode 26 sets for a new app.
    pub default_isolation: String,
    /// For a test target, the target it tests: the app it runs in or the one it's for.
    pub tests: Option<String>,
    /// The package products it links.
    pub products: Vec<String>,
    /// The Swift files it compiles, as the project lists them.
    pub sources: Sources,
}

/// A target's Swift sources, each path from the project's directory: the files its Sources build
/// phase lists, and the folders Xcode 16 keeps in step with the disk, where every file is the
/// target's but those an exception names. A folder's files are on the disk, not in the project:
/// [`Sources::files`] lists them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sources {
    pub listed: Vec<PathBuf>,
    pub folders: Vec<PathBuf>,
    /// Files in its folders that aren't its own.
    pub excluded: BTreeSet<PathBuf>,
    /// Files in other targets' folders that are its own too.
    pub added: Vec<PathBuf>,
}

impl Sources {
    /// Every Swift file the target compiles, from `directory`, the project's: those listed, those
    /// in its folders but the excluded, and those added, in order, each once.
    pub fn files(&self, directory: &Path) -> Vec<PathBuf> {
        let in_folders = self.folders.iter().flat_map(|folder| {
            let mut inside = Vec::new();
            walk(directory, folder, &mut inside);
            inside.sort();
            inside
        });
        let candidates = self
            .listed
            .iter()
            .cloned()
            .chain(in_folders.filter(|file| !self.excluded.contains(file)))
            .chain(self.added.iter().cloned());
        let mut found = BTreeSet::new();
        candidates
            .filter(|file| is_swift(file) && found.insert(file.clone()))
            .collect()
    }
}

fn is_swift(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "swift")
}

/// The files under `folder`, from `directory`, at any depth, skipping hidden ones.
fn walk(directory: &Path, folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory.join(folder)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let relative = folder.join(&name);
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(directory, &relative, found),
            Ok(_) => found.push(relative),
            Err(_) => {}
        }
    }
}

/// A project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    /// `objectVersion`: the file's format, which Xcode's version decides.
    pub object_version: Option<u32>,
    /// `LastUpgradeCheck`: the Xcode that last saved it.
    pub last_upgrade: Option<XcodeVersion>,
    pub targets: Vec<Target>,
    pub packages: Vec<Package>,
}

impl Project {
    /// The project `text`, a `project.pbxproj`, describes, the configuration files it builds on
    /// read with `read`, by their path from the project's directory (the `.xcodeproj`'s).
    pub fn read(text: &str, read: &dyn Fn(&Path) -> Option<String>) -> Result<Self, String> {
        let file = plist::parse(text).map_err(|error| error.to_string())?;
        let objects = file
            .get("objects")
            .and_then(Value::as_dictionary)
            .ok_or("it has no objects")?;
        let root = file
            .str("rootObject")
            .and_then(|id| objects.get(id))
            .ok_or("its root object isn't there")?;
        let reading = Reading::new(objects, root, read);
        let attributes = root.get("attributes");
        Ok(Self {
            object_version: file.str("objectVersion").and_then(|v| v.parse().ok()),
            last_upgrade: attributes
                .and_then(|attributes| attributes.str("LastUpgradeCheck"))
                .and_then(XcodeVersion::of_upgrade_check),
            targets: root
                .strs("targets")
                .into_iter()
                .filter_map(|id| reading.target(id))
                .collect(),
            packages: reading.packages(),
        })
    }

    /// The target with the id `id`.
    pub fn target(&self, id: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.id == id)
    }
}

/// A project's objects, as its targets are read from them.
pub(super) struct Reading<'a> {
    objects: &'a BTreeMap<String, Value>,
    root: &'a Value,
    /// Each file's or group's group, by id.
    parents: BTreeMap<&'a str, &'a str>,
    /// A configuration file's text, by its path from the project's directory.
    read: &'a dyn Fn(&Path) -> Option<String>,
    /// The project's own build settings, which each target's add to.
    settings: BTreeMap<String, String>,
    /// Each target's name, by its id.
    names: BTreeMap<&'a str, &'a str>,
}

impl<'a> Reading<'a> {
    pub(super) fn new(
        objects: &'a BTreeMap<String, Value>,
        root: &'a Value,
        read: &'a dyn Fn(&Path) -> Option<String>,
    ) -> Self {
        let parents = objects
            .iter()
            .flat_map(|(id, object)| {
                object
                    .strs("children")
                    .into_iter()
                    .map(move |child| (child, id.as_str()))
            })
            .collect();
        let mut reading = Self {
            objects,
            root,
            parents,
            read,
            settings: BTreeMap::new(),
            names: BTreeMap::new(),
        };
        reading.settings = reading.configured(root, &BTreeMap::new());
        reading.names = root
            .strs("targets")
            .into_iter()
            .filter_map(|id| Some((id, objects.get(id)?.str("name")?)))
            .collect();
        reading
    }

    /// Where the file or group `id` is, from the project's directory: its path through each
    /// group it's in, up to the project's own, or from the project's directory itself. `None` for
    /// one in the SDK or the build's products.
    pub(super) fn path_of(&self, id: &str) -> Option<PathBuf> {
        let mut parts = Vec::new();
        let mut here = id;
        loop {
            let object = self.object(here)?;
            if let Some(path) = object.str("path") {
                parts.push(path);
            }
            match object.str("sourceTree").unwrap_or("<group>") {
                "<group>" => match self.parents.get(here) {
                    Some(parent) => here = parent,
                    None => break,
                },
                "SOURCE_ROOT" => break,
                "<absolute>" => return Some(PathBuf::from(parts.first()?)),
                _ => return None,
            }
        }
        Some(parts.iter().rev().collect())
    }

    /// The settings of `owner`'s Debug configuration, or its first, on `under`: the file it
    /// builds on, then its own.
    fn configured(
        &self,
        owner: &Value,
        under: &BTreeMap<String, String>,
    ) -> BTreeMap<String, String> {
        let mut settings = under.clone();
        let Some(configuration) = self.configuration(owner) else {
            return settings;
        };
        let base = configuration
            .str("baseConfigurationReference")
            .and_then(|id| self.path_of(id))
            .or_else(|| {
                let anchor = configuration.str("baseConfigurationReferenceAnchor")?;
                let relative = configuration.str("baseConfigurationReferenceRelativePath")?;
                Some(self.path_of(anchor)?.join(relative))
            });
        if let Some(base) = base {
            xcconfig::apply(&base, self.read, &mut settings);
        }
        for (key, value) in own_settings(configuration) {
            let set = xcconfig::inherited(&value, settings.get(&key).map(String::as_str));
            settings.insert(key, set);
        }
        settings
    }

    /// `owner`'s Debug configuration, or its first.
    fn configuration(&self, owner: &Value) -> Option<&'a Value> {
        let list = self.object(owner.str("buildConfigurationList")?)?;
        let configurations: Vec<&Value> = list
            .strs("buildConfigurations")
            .into_iter()
            .filter_map(|id| self.object(id))
            .collect();
        configurations
            .iter()
            .find(|configuration| configuration.str("name") == Some("Debug"))
            .or_else(|| configurations.first())
            .copied()
    }

    fn object(&self, id: &str) -> Option<&'a Value> {
        self.objects.get(id)
    }

    /// The target `id`, with the project's settings under its own.
    fn target(&self, id: &str) -> Option<Target> {
        let target = self.object(id)?;
        let settings = self.configured(target, &self.settings);
        let kind = Kind::of(target.str("productType").unwrap_or_default());
        let tests = kind
            .is_tests()
            .then(|| self.tested(id, target, &settings))
            .flatten();
        let platforms = platforms(&settings);
        let deployment = platforms
            .iter()
            .filter_map(|platform| {
                let version = settings.get(platform.deployment_setting())?;
                Some((*platform, version.clone()))
            })
            .collect();
        let products = target
            .strs("packageProductDependencies")
            .into_iter()
            .filter_map(|dependency| self.object(dependency)?.str("productName"))
            .map(str::to_owned)
            .collect();
        let name = target.str("name")?;
        let setting = |name: &str| settings.get(name).cloned().unwrap_or_default();
        Some(Target {
            id: id.to_owned(),
            name: name.to_owned(),
            module: module_name(&settings, name),
            kind,
            platforms,
            deployment,
            swift_version: settings.get("SWIFT_VERSION").cloned(),
            compilation_conditions: setting("SWIFT_ACTIVE_COMPILATION_CONDITIONS"),
            other_swift_flags: setting("OTHER_SWIFT_FLAGS"),
            default_isolation: setting("SWIFT_DEFAULT_ACTOR_ISOLATION"),
            tests,
            products,
            sources: self.sources(id, target),
        })
    }

    /// The target the test target `id` tests: the project's `TestTargetID` for it, else its
    /// `TEST_TARGET_NAME`, else the app its `TEST_HOST` runs in.
    fn tested(
        &self,
        id: &str,
        target: &Value,
        settings: &BTreeMap<String, String>,
    ) -> Option<String> {
        let by_attribute = self
            .root
            .get("attributes")
            .and_then(|attributes| attributes.get("TargetAttributes"))
            .and_then(|all| all.get(id))
            .and_then(|attributes| attributes.str("TestTargetID"))
            .map(str::to_owned);
        let by_name = || {
            let name = settings.get("TEST_TARGET_NAME")?;
            let (id, _) = self.names.iter().find(|(_, n)| *n == name)?;
            Some((*id).to_owned())
        };
        by_attribute
            .or_else(by_name)
            .or_else(|| host(settings, &self.names))
            .or_else(|| self.depended_on(target))
    }

    /// The Swift sources of the target `id`, `target`.
    fn sources(&self, id: &str, target: &Value) -> Sources {
        let listed = target
            .strs("buildPhases")
            .into_iter()
            .filter_map(|phase| self.object(phase))
            .filter(|phase| phase.str("isa") == Some("PBXSourcesBuildPhase"))
            .flat_map(|phase| phase.strs("files"))
            .filter_map(|file| self.object(file)?.str("fileRef"))
            .filter_map(|reference| self.path_of(reference))
            .filter(|path| is_swift(path))
            .collect();
        let own: Vec<&str> = target.strs("fileSystemSynchronizedGroups");
        let folders = own.iter().filter_map(|group| self.path_of(group)).collect();
        let (excluded, added) = self.exceptions(id, &own);
        Sources {
            listed,
            folders,
            excluded,
            added,
        }
    }

    /// The files the synchronized folders' exceptions name for the target `id`, whose own folders
    /// are `own`: those in its own folders aren't its, and those in others' are.
    fn exceptions(&self, id: &str, own: &[&str]) -> (BTreeSet<PathBuf>, Vec<PathBuf>) {
        let named: Vec<(bool, PathBuf)> = self
            .objects
            .iter()
            .filter(|(_, group)| group.str("isa") == Some("PBXFileSystemSynchronizedRootGroup"))
            .filter_map(|(group_id, group)| {
                let folder = self.path_of(group_id)?;
                let is_own = own.contains(&group_id.as_str());
                let files: Vec<(bool, PathBuf)> = group
                    .strs("exceptions")
                    .into_iter()
                    .filter_map(|set| self.object(set))
                    .filter(|set| set.str("target") == Some(id))
                    .flat_map(|set| set.strs("membershipExceptions"))
                    .map(|file| (is_own, folder.join(file)))
                    .collect();
                Some(files)
            })
            .flatten()
            .collect();
        let excluded = named
            .iter()
            .filter(|(is_own, _)| *is_own)
            .map(|(_, file)| file.clone())
            .collect();
        let added = named
            .into_iter()
            .filter(|(is_own, _)| !*is_own)
            .map(|(_, file)| file)
            .collect();
        (excluded, added)
    }

    /// The first target `target` depends on that isn't itself tests: the framework a framework's
    /// tests are for.
    fn depended_on(&self, target: &Value) -> Option<String> {
        target.strs("dependencies").into_iter().find_map(|id| {
            let depended = self.object(id)?.str("target")?;
            let kind = Kind::of(
                self.object(depended)?
                    .str("productType")
                    .unwrap_or_default(),
            );
            (!kind.is_tests()).then(|| depended.to_owned())
        })
    }

    /// The packages the project depends on.
    fn packages(&self) -> Vec<Package> {
        self.root
            .strs("packageReferences")
            .into_iter()
            .filter_map(|id| self.object(id))
            .filter_map(|reference| match reference.str("isa")? {
                "XCRemoteSwiftPackageReference" => Some(Package::Remote {
                    url: reference.str("repositoryURL")?.to_owned(),
                }),
                "XCLocalSwiftPackageReference" => Some(Package::Local {
                    path: reference.str("relativePath")?.to_owned(),
                }),
                _ => None,
            })
            .collect()
    }
}

/// A configuration's own build settings, as strings: a list's items joined by spaces, as Xcode
/// reads them.
fn own_settings(configuration: &Value) -> BTreeMap<String, String> {
    let Some(entries) = configuration
        .get("buildSettings")
        .and_then(Value::as_dictionary)
    else {
        return BTreeMap::new();
    };
    entries
        .iter()
        .filter_map(|(key, value)| {
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Array(items) => items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => return None,
            };
            Some((key.clone(), text))
        })
        .collect()
}

/// The platforms `settings` build for: `SUPPORTED_PLATFORMS`, else the SDK's, else macOS, the
/// SDK Xcode builds with when nothing names one.
fn platforms(settings: &BTreeMap<String, String>) -> BTreeSet<Platform> {
    let named = settings
        .get("SUPPORTED_PLATFORMS")
        .filter(|names| !names.contains("$("))
        .or_else(|| settings.get("SDKROOT"));
    match named {
        Some(names) => names
            .split_whitespace()
            .filter_map(Platform::of_sdk)
            .collect(),
        None => [Platform::MacOs].into_iter().collect(),
    }
}

/// The module a target named `name` builds, as Xcode names it: the first of `PRODUCT_MODULE_NAME`
/// and `PRODUCT_NAME` that says it without another setting, `$(TARGET_NAME)` read as `name`, else
/// `name`; each character an identifier can't hold made `_`, as Xcode's `c99extidentifier` does.
fn module_name(settings: &BTreeMap<String, String>, name: &str) -> String {
    let said = ["PRODUCT_MODULE_NAME", "PRODUCT_NAME"]
        .iter()
        .filter_map(|key| settings.get(*key))
        .map(|value| {
            value
                .replace("$(TARGET_NAME)", name)
                .replace("${TARGET_NAME}", name)
        })
        .find(|value| !value.is_empty() && !value.contains('$'))
        .unwrap_or_else(|| name.to_owned());
    let mut module: String = said
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if module.starts_with(|c: char| c.is_ascii_digit()) {
        module.insert(0, '_');
    }
    module
}

/// The app a test target runs in, from its `TEST_HOST`, `$(BUILT_PRODUCTS_DIR)/App.app/…`.
fn host(settings: &BTreeMap<String, String>, names: &BTreeMap<&str, &str>) -> Option<String> {
    let test_host = settings.get("TEST_HOST")?;
    let app = test_host
        .split('/')
        .find_map(|part| part.strip_suffix(".app"))?;
    names
        .iter()
        .find(|(_, name)| **name == app)
        .map(|(id, _)| (*id).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_xcodes_versions_both_ways() {
        let v = |major, minor, patch| XcodeVersion {
            major,
            minor,
            patch,
        };
        assert_eq!(XcodeVersion::of_upgrade_check("2700"), Some(v(27, 0, 0)));
        assert_eq!(XcodeVersion::of_upgrade_check("1640"), Some(v(16, 4, 0)));
        assert_eq!(XcodeVersion::of_upgrade_check("0930"), Some(v(9, 3, 0)));
        assert_eq!(
            XcodeVersion::of_xcodebuild("Xcode 26.6\nBuild version 17G5"),
            Some(v(26, 6, 0))
        );
        assert_eq!(
            XcodeVersion::of_xcodebuild("Xcode 16.4.1\n"),
            Some(v(16, 4, 1))
        );
        assert_eq!(XcodeVersion::of_xcodebuild("xcode-select: error"), None);
        assert!(v(27, 0, 0) > v(26, 6, 0));
        assert_eq!(v(26, 6, 0).to_string(), "26.6");
        assert_eq!(v(16, 4, 1).to_string(), "16.4.1");
    }

    #[test]
    fn a_platforms_simulator_is_the_platform() {
        let mut settings = BTreeMap::new();
        settings.insert(
            "SUPPORTED_PLATFORMS".to_owned(),
            "iphoneos iphonesimulator macosx".to_owned(),
        );
        settings.insert("SDKROOT".to_owned(), "iphoneos".to_owned());
        assert_eq!(
            platforms(&settings),
            [Platform::MacOs, Platform::Ios].into_iter().collect()
        );
        settings.remove("SUPPORTED_PLATFORMS");
        assert_eq!(platforms(&settings), [Platform::Ios].into_iter().collect());
        settings.remove("SDKROOT");
        assert_eq!(
            platforms(&settings),
            [Platform::MacOs].into_iter().collect()
        );
        assert!(!Platform::WatchOs.runs_tests());
    }

    #[test]
    fn a_targets_module_is_the_name_import_uses() {
        let with = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        assert_eq!(module_name(&with(&[]), "Kingfisher"), "Kingfisher");
        assert_eq!(
            module_name(&with(&[("PRODUCT_NAME", "$(TARGET_NAME)")]), "My App"),
            "My_App"
        );
        assert_eq!(
            module_name(&with(&[("PRODUCT_NAME", "Core")]), "Core-macOS"),
            "Core"
        );
        assert_eq!(
            module_name(
                &with(&[
                    ("PRODUCT_MODULE_NAME", "$(PRODUCT_NAME:c99extidentifier)"),
                    ("PRODUCT_NAME", "Alamofire"),
                ]),
                "Alamofire macOS"
            ),
            "Alamofire"
        );
        assert_eq!(module_name(&with(&[]), "3D"), "_3D");
    }
}
