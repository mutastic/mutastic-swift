//! What decides a target's `#if`s in the build its mutants run in: a debug build's own conditions,
//! what its manifest defines (`.define("FEATURE")`, a trait that's on), the language version its
//! code is read as, the features turned on, and the packages it can import. The site finder makes
//! no mutant in a branch the build leaves out, so taking a target for what it isn't leaves out the
//! code that's built, and makes mutants no test can reach in the code that isn't.
//!
//! An Xcode target's are in its Debug build settings, and it may be for the iOS Simulator, where
//! `#if os(iOS)` holds and AppKit isn't.
//!
//! `swift package dump-package` gives the manifest as SwiftPM reads it. It has settings that
//! `describe` leaves out, each with the platforms, configuration and traits it's for.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::project::package::ToolsTmp;
use crate::project::xcode::pbxproj::{Platform, Target};
use crate::project::xcode::xcconfig::inherited;

/// What a target is built with that its `#if`s can ask for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conditions {
    /// The compiler's arguments that decide one: `-D`, `-swift-version`, `-enable-…-feature`.
    pub arguments: Vec<String>,
    /// The modules `canImport` finds besides the platform's: the targets and products it uses.
    pub modules: Vec<String>,
    /// Those of them that are `.xcframework`s, built for Apple's platforms alone.
    pub frameworks: Vec<String>,
    /// Whether what doesn't say otherwise is on the main actor: `.defaultIsolation(MainActor.self)`.
    pub on_main_actor: bool,
}

impl Conditions {
    /// The site finder's options for the target's files: the configuration the compiler prints for
    /// its arguments, written into `printed`, else what each argument says, as Swift 6.2's compiler
    /// prints none; and the modules it can import.
    pub fn for_the_finder(&self, printed: Option<&Path>) -> Vec<String> {
        let mut options = printed
            .and_then(|printed| self.as_the_compiler_prints(printed))
            .unwrap_or_else(|| self.piece_by_piece());
        for module in &self.modules {
            options.extend(["--can-import".to_owned(), module.clone()]);
        }
        options
    }

    /// `--build-config` and the file in `printed` that holds what the compiler printed. Targets
    /// with the same arguments share one.
    fn as_the_compiler_prints(&self, printed: &Path) -> Option<Vec<String>> {
        let file = printed.join(format!(
            "{:x}.json",
            Sha256::digest(self.arguments.join("\0"))
        ));
        if !file.is_file() {
            let output = Command::new("swiftc")
                .env("TMPDIR", printed)
                .args(["-frontend", "-parse", "-print-static-build-config"])
                .args(&self.arguments)
                .arg("/dev/null")
                .output()
                .ok()
                .filter(|output| output.stdout.starts_with(b"{"))?;
            std::fs::write(&file, output.stdout).ok()?;
        }
        Some(vec![
            "--build-config".to_owned(),
            file.to_string_lossy().into_owned(),
        ])
    }

    /// The options the arguments come to one by one: `-DCI` as `--define CI`.
    fn piece_by_piece(&self) -> Vec<String> {
        let mut options = Vec::new();
        let mut after = self.arguments.iter();
        while let Some(argument) = after.next() {
            let (option, value) = match argument.as_str() {
                "-swift-version" => ("--language-version", after.next().cloned()),
                "-target" => ("--simulator", after.next().map(|_| "iOS".to_owned())),
                "-enable-upcoming-feature" | "-enable-experimental-feature" => {
                    ("--feature", after.next().cloned())
                }
                "-strict-memory-safety" => ("--feature", Some("StrictMemorySafety".to_owned())),
                "-D" => ("--define", after.next().cloned()),
                other => ("--define", other.strip_prefix("-D").map(str::to_owned)),
            };
            options.extend(
                value
                    .map(|value| [option.to_owned(), value])
                    .into_iter()
                    .flatten(),
            );
        }
        options
    }
}

/// What a build is, beyond the manifest: the machine's, the compiler's and the command line's.
#[derive(Debug, Clone, Copy)]
pub struct Build<'a> {
    /// `macos` or `linux`, as a manifest's condition names it.
    pub platform: &'a str,
    /// The compiler's version, `(6, 4)`.
    pub compiler: (u32, u32),
    /// The build's own arguments, those after `--`.
    pub words: &'a [String],
}

/// The conditions of each target of the package at `package`, by the target's name.
pub fn read(package: &Path, build: Build<'_>) -> io::Result<BTreeMap<String, Conditions>> {
    let output = ToolsTmp::of(package).and_then(|tmp| {
        Command::new("swift")
            .env("TMPDIR", tmp.path())
            .args(["package", "--package-path"])
            .arg(package)
            .arg("dump-package")
            .output()
    })?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "swift package dump-package failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    serde_json::from_slice(&output.stdout)
        .map(|manifest| of(&manifest, build))
        .map_err(|error| io::Error::other(format!("swift package dump-package: {error}")))
}

/// The conditions of an Xcode project's `target`, built for `platform` with `modules` beside it:
/// what its Debug settings say, but for those the command line's `words` set instead,
/// `SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI`.
pub fn of_xcode(
    target: &Target,
    platform: Platform,
    modules: &[String],
    words: &[String],
) -> Conditions {
    let setting = |name: &str, own: &str| {
        words
            .iter()
            .filter_map(|word| word.strip_prefix(name)?.strip_prefix('='))
            .next_back()
            .map_or_else(|| own.to_owned(), |set| inherited(set, Some(own)))
    };
    let mut arguments = Vec::new();
    if platform == Platform::Ios {
        arguments.extend(["-target".to_owned(), SIMULATOR.to_owned()]);
    }
    let version = target.swift_version.as_deref().unwrap_or_default();
    let version = setting("SWIFT_VERSION", version);
    if !version.is_empty() {
        arguments.extend(["-swift-version".to_owned(), language_mode(&version)]);
    }
    let on = setting(
        "SWIFT_ACTIVE_COMPILATION_CONDITIONS",
        &target.compilation_conditions,
    );
    // A `$(…)` left is a setting of Xcode's own, which isn't read.
    let on = on.split_whitespace().filter(|name| !name.contains('$'));
    arguments.extend(on.map(|name| format!("-D{name}")));
    let flags = setting("OTHER_SWIFT_FLAGS", &target.other_swift_flags);
    let flags: Vec<String> = flags.split_whitespace().map(str::to_owned).collect();
    arguments.extend(deciding(&flags));
    Conditions {
        arguments,
        modules: modules.iter().chain(&target.products).cloned().collect(),
        frameworks: Vec::new(),
        on_main_actor: setting("SWIFT_DEFAULT_ACTOR_ISOLATION", &target.default_isolation)
            == "MainActor",
    }
}

/// The iOS Simulator as the compiler names it. No `#if` asks which iOS.
const SIMULATOR: &str = if cfg!(target_arch = "aarch64") {
    "arm64-apple-ios17.0-simulator"
} else {
    "x86_64-apple-ios17.0-simulator"
};

/// `SWIFT_VERSION` as the compiler takes it: `5` for `5.0`, and `4.2` as it is.
fn language_mode(version: &str) -> String {
    let major = version.split('.').next().unwrap_or(version);
    if version == "4.2" { version } else { major }.to_owned()
}

/// Where the SDK `platform`'s targets are built against is, whose modules `canImport` finds; none
/// where Xcode has none.
#[cfg(target_os = "macos")]
pub fn sdk(platform: Platform) -> Option<PathBuf> {
    let name = match platform {
        Platform::Ios => "iphonesimulator",
        _ => "macosx",
    };
    let output = Command::new("xcrun")
        .args(["--sdk", name, "--show-sdk-path"])
        .output()
        .ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    path.is_dir().then_some(path)
}

/// None: only a Mac has Apple's SDKs.
#[cfg(not(target_os = "macos"))]
pub fn sdk(_platform: Platform) -> Option<PathBuf> {
    None
}

/// The conditions of each target `manifest` holds.
fn of(manifest: &Value, build: Build<'_>) -> BTreeMap<String, Conditions> {
    let traits = traits_on(manifest, build.words);
    let holds = |condition: &Value| holds(condition, build.platform, &traits);
    let frameworks: BTreeSet<&str> = list(&manifest["targets"])
        .iter()
        .filter(|target| is_framework(target))
        .filter_map(|target| target["name"].as_str())
        .collect();
    list(&manifest["targets"])
        .iter()
        .map(|target| {
            let mut arguments = everywhere(manifest, build);
            arguments.extend(traits.iter().map(|name| format!("-D{name}")));
            if list(&target["resources"]).is_empty() {
                arguments.push("-DSWIFT_MODULE_RESOURCE_BUNDLE_UNAVAILABLE".to_owned());
            }
            for setting in list(&target["settings"]) {
                if setting["tool"].as_str() == Some("swift") && holds(&setting["condition"]) {
                    arguments.extend(of_setting(&setting["kind"]));
                }
            }
            // The command line's last, as the build puts them.
            arguments.extend(passed(build.words));
            let modules: Vec<String> = list(&target["dependencies"])
                .iter()
                .filter_map(|dependency| imported(dependency, holds))
                .collect();
            let name = target["name"].as_str().unwrap_or_default().to_owned();
            let frameworks = modules
                .iter()
                .filter(|module| frameworks.contains(module.as_str()))
                .cloned()
                .collect();
            let on_main_actor = list(&target["settings"]).iter().any(|setting| {
                holds(&setting["condition"])
                    && setting["kind"]["defaultIsolation"]["_0"].as_str() == Some("MainActor")
            });
            let conditions = Conditions {
                on_main_actor,
                arguments,
                modules,
                frameworks,
            };
            (name, conditions)
        })
        .collect()
}

/// Whether `target` is an `.xcframework`, in the package or fetched.
fn is_framework(target: &Value) -> bool {
    target["type"].as_str() == Some("binary")
        && ["path", "url"]
            .iter()
            .filter_map(|key| target[key].as_str())
            .any(|from| from.contains(".xcframework"))
}

/// What a debug build turns on in every target.
fn everywhere(manifest: &Value, build: Build<'_>) -> Vec<String> {
    let mut arguments = vec![
        "-swift-version".to_owned(),
        language(manifest, build.compiler.0),
        "-DSWIFT_PACKAGE".to_owned(),
        "-DDEBUG".to_owned(),
    ];
    if by_swift_build(build) {
        arguments.push("-DXcode".to_owned());
    }
    arguments
}

/// Whether Swift Build builds the package, Swift 6.4's default, and not SwiftPM's own build
/// system: it defines `Xcode`, as Xcode does.
fn by_swift_build(build: Build<'_>) -> bool {
    let named = build.words.iter().enumerate().find_map(|(at, word)| {
        let rest = word.strip_prefix("--build-system")?;
        rest.strip_prefix('=')
            .or_else(|| build.words.get(at + 1).map(String::as_str))
    });
    match named {
        Some(system) => system != "native",
        None => build.compiler >= (6, 4),
    }
}

/// The language version the package's targets are read as, unless one says its own: the newest the
/// manifest names that this compiler has, else the one its tools version starts with.
fn language(manifest: &Value, compiler: u32) -> String {
    let major = |version: &str| {
        version
            .split('.')
            .next()
            .and_then(|n| n.parse::<u32>().ok())
    };
    let named = list(&manifest["swiftLanguageVersions"])
        .iter()
        .filter_map(Value::as_str)
        .filter(|version| major(version).is_some_and(|major| major <= compiler))
        .max_by_key(|version| major(version));
    if let Some(named) = named {
        return named.to_owned();
    }
    let tools = manifest["toolsVersion"]["_version"].as_str();
    tools.and_then(major).unwrap_or(5).to_string()
}

/// The traits the build turns on, each with those it turns on in turn: the ones `--traits` names,
/// all of them for `--enable-all-traits`, else the package's defaults.
fn traits_on(manifest: &Value, words: &[String]) -> BTreeSet<String> {
    let traits: BTreeMap<&str, Vec<&str>> = list(&manifest["traits"])
        .iter()
        .filter_map(|each| {
            let on = list(&each["enabledTraits"]);
            Some((
                each["name"].as_str()?,
                on.iter().filter_map(Value::as_str).collect(),
            ))
        })
        .collect();
    let mut next: Vec<&str> = vec!["default"];
    for (at, word) in words.iter().enumerate() {
        let named = match word.as_str() {
            "--enable-all-traits" => {
                next = traits.keys().copied().collect();
                continue;
            }
            "--disable-default-traits" => {
                next.clear();
                continue;
            }
            "--traits" => words.get(at + 1).map(String::as_str),
            _ => word.strip_prefix("--traits="),
        };
        if let Some(named) = named {
            next = named
                .split(',')
                .map(str::trim)
                .map(|name| if name == "defaults" { "default" } else { name })
                .collect();
        }
    }
    let mut on = BTreeSet::new();
    while let Some(name) = next.pop() {
        if let Some(turns_on) = traits.get(name)
            && on.insert(name.to_owned())
        {
            next.extend(turns_on);
        }
    }
    on.remove("default");
    on
}

/// Whether a setting or dependency under `condition` is part of this build, a debug one: with no
/// condition, it always is.
fn holds(condition: &Value, platform: &str, traits: &BTreeSet<String>) -> bool {
    let named = |key: &str| -> Vec<&str> {
        list(&condition[key])
            .iter()
            .filter_map(Value::as_str)
            .collect()
    };
    let platforms = named("platformNames");
    let wanted = named("traits");
    condition["config"]
        .as_str()
        .is_none_or(|config| config == "debug")
        && (platforms.is_empty() || platforms.contains(&platform))
        && (wanted.is_empty() || wanted.iter().any(|name| traits.contains(*name)))
}

/// The compiler's arguments for a Swift setting that an `#if` can ask for; none for another.
fn of_setting(kind: &Value) -> Vec<String> {
    let value = |name: &str| kind[name]["_0"].as_str().map(str::to_owned);
    if let Some(name) = value("define") {
        return vec![format!("-D{name}")];
    }
    if let Some(name) = value("enableUpcomingFeature") {
        return vec!["-enable-upcoming-feature".to_owned(), name];
    }
    if let Some(name) = value("enableExperimentalFeature") {
        return vec!["-enable-experimental-feature".to_owned(), name];
    }
    if let Some(version) = value("swiftLanguageMode") {
        return vec!["-swift-version".to_owned(), version];
    }
    if kind.get("strictMemorySafety").is_some() {
        return vec!["-strict-memory-safety".to_owned()];
    }
    let flags: Vec<String> = list(&kind["unsafeFlags"]["_0"])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    deciding(&flags)
}

/// The arguments the command line hands the compiler, each after an `-Xswiftc`, that an `#if` can
/// ask for.
fn passed(words: &[String]) -> Vec<String> {
    let given: Vec<String> = words
        .windows(2)
        .filter(|pair| pair[0] == "-Xswiftc")
        .map(|pair| pair[1].clone())
        .collect();
    deciding(&given)
}

/// Those of the compiler's `flags` that decide an `#if`, as the compiler's frontend takes them too.
/// Others are left out: the frontend doesn't take every one the driver does.
fn deciding(flags: &[String]) -> Vec<String> {
    const WITH_A_VALUE: [&str; 4] = [
        "-D",
        "-swift-version",
        "-enable-upcoming-feature",
        "-enable-experimental-feature",
    ];
    let mut kept = Vec::new();
    // `-Xfrontend` only says the next is the frontend's.
    let mut after = flags.iter().filter(|flag| *flag != "-Xfrontend");
    while let Some(flag) = after.next() {
        if WITH_A_VALUE.contains(&flag.as_str()) {
            if let Some(value) = after.next() {
                kept.extend([flag.clone(), value.clone()]);
            }
        } else if flag.starts_with("-D") || flag == "-strict-memory-safety" {
            kept.push(flag.clone());
        }
    }
    kept
}

/// The module a dependency lets its target import, when it's part of this build. A product's is
/// taken to have its name, as nearly all do.
fn imported(dependency: &Value, holds: impl Fn(&Value) -> bool) -> Option<String> {
    // `{"byName": ["Core", condition]}`, `{"target": […]}`, or `{"product": ["NIO", "swift-nio",
    // aliases, condition]}`.
    let (_, parts) = dependency.as_object()?.iter().next()?;
    let parts = parts.as_array()?;
    let condition = parts.last().filter(|last| last.is_object());
    condition
        .is_none_or(holds)
        .then(|| parts.first()?.as_str().map(str::to_owned))
        .flatten()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::xcode::pbxproj::{Kind, Sources};

    fn manifest(text: &str) -> Value {
        serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}"))
    }

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    fn on_linux(words: &[String]) -> Build<'_> {
        Build {
            platform: "linux",
            compiler: (6, 3),
            words,
        }
    }

    /// The conditions of the target `A` in a package with these settings and dependencies.
    fn of_a(settings: &str, dependencies: &str, build: Build<'_>) -> Conditions {
        let package = manifest(&format!(
            r#"{{"toolsVersion": {{"_version": "6.1.0"}},
                "traits": [{{"name": "default", "enabledTraits": ["One"]}},
                           {{"name": "One", "enabledTraits": ["Two"]}},
                           {{"name": "Two", "enabledTraits": []}},
                           {{"name": "Three", "enabledTraits": []}},
                           {{"enabledTraits": ["Three"]}}],
                "targets": [{{"name": "A", "resources": [{{}}], "settings": [{settings}],
                              "dependencies": [{dependencies}]}}]}}"#
        ));
        of(&package, build).remove("A").unwrap_or_default()
    }

    #[test]
    fn a_debug_build_with_its_default_traits_is_what_conditions_are_asked_of() {
        assert_eq!(
            of_a("", "", on_linux(&[])).arguments,
            words("-swift-version 6 -DSWIFT_PACKAGE -DDEBUG -DOne -DTwo")
        );
    }

    #[test]
    fn each_setting_an_if_can_ask_for_is_the_compilers_argument() {
        let settings = r#"
            {"tool": "swift", "kind": {"define": {"_0": "FEATURE"}}},
            {"tool": "c", "kind": {"define": {"_0": "ONLY_C"}}},
            {"tool": "swift", "kind": {"define": {"_0": "MAC"}},
             "condition": {"platformNames": ["macos"]}},
            {"tool": "swift", "kind": {"define": {"_0": "FAST"}},
             "condition": {"platformNames": [], "config": "release"}},
            {"tool": "swift", "kind": {"define": {"_0": "WITH_TWO"}},
             "condition": {"platformNames": ["linux"], "config": "debug", "traits": ["Two"]}},
            {"tool": "swift", "kind": {"define": {"_0": "WITH_THREE"}},
             "condition": {"platformNames": [], "traits": ["Three"]}},
            {"tool": "swift", "kind": {"define": {"_0": "WITH_EITHER"}},
             "condition": {"platformNames": [], "traits": ["Three", "Two"]}},
            {"tool": "swift", "kind": {"enableUpcomingFeature": {"_0": "ExistentialAny"}}},
            {"tool": "swift", "kind": {"enableExperimentalFeature": {"_0": "Lifetimes"}}},
            {"tool": "swift", "kind": {"swiftLanguageMode": {"_0": "5"}}},
            {"tool": "swift", "kind": {"strictMemorySafety": {}}},
            {"tool": "swift", "kind": {"defaultIsolation": {"_0": "MainActor"}}},
            {"tool": "swift", "kind": {"unsafeFlags": {"_0":
              ["-Ounchecked", "-DUNSAFE", "-Xfrontend", "-enable-experimental-feature",
               "-Xfrontend", "Extern", "-D"]}}}"#;
        let built = of_a(settings, "", on_linux(&[]));
        assert!(built.on_main_actor);
        for elsewhere in [
            r#"{"tool": "swift", "kind": {"define": {"_0": "FEATURE"}}}"#,
            r#"{"tool": "swift", "kind": {"defaultIsolation": {"_0": "MainActor"}},
                "condition": {"platformNames": ["macos"]}}"#,
        ] {
            assert!(!of_a(elsewhere, "", on_linux(&[])).on_main_actor);
        }
        let arguments = built.arguments;
        assert_eq!(
            arguments[6..],
            words(
                "-DFEATURE -DWITH_TWO -DWITH_EITHER -enable-upcoming-feature ExistentialAny \
                 -enable-experimental-feature Lifetimes -swift-version 5 -strict-memory-safety \
                 -DUNSAFE -enable-experimental-feature Extern"
            )
        );
    }

    #[test]
    fn the_command_lines_defines_and_traits_are_the_builds() {
        for (line, defines) in [
            ("--traits Three", "-DThree"),
            ("--traits=defaults,Three", "-DOne -DThree -DTwo"),
            ("--traits One", "-DOne -DTwo"),
            ("--disable-default-traits", ""),
            ("--enable-all-traits", "-DOne -DThree -DTwo"),
            ("--traits Unknown -Xswiftc -DCI -Xswiftc -O", "-DCI"),
            (
                "--traits Unknown -Xcc -DONLY_C -Xswiftc -strict-memory-safety",
                "-strict-memory-safety",
            ),
            ("--disable-default-traits --build-system swiftbuild", ""),
        ] {
            let given = words(line);
            let arguments = of_a("", "", on_linux(&given)).arguments;
            let after = if line.contains("swiftbuild") {
                assert_eq!(arguments[4], "-DXcode");
                5
            } else {
                4
            };
            assert_eq!(arguments[after..], words(defines), "{line}");
        }
    }

    #[test]
    fn swift_build_defines_xcode_as_xcode_does() {
        let by = |compiler, line: &str| {
            let words = words(line);
            by_swift_build(Build {
                platform: "macos",
                compiler,
                words: &words,
            })
        };
        assert!(by((6, 4), ""));
        assert!(!by((6, 3), ""));
        assert!(!by((6, 4), "--build-system=native"));
        assert!(!by((6, 4), "--build-system native"));
        assert!(by((6, 3), "--build-system=swiftbuild"));
    }

    #[test]
    fn a_compiler_that_prints_no_configuration_has_each_argument_told() {
        let conditions = Conditions {
            arguments: words(
                "-swift-version 5 -DDEBUG -D CI -enable-upcoming-feature ExistentialAny \
                 -strict-memory-safety",
            ),
            modules: vec!["Core".to_owned()],
            frameworks: Vec::new(),
            on_main_actor: false,
        };
        let told = words(
            "--language-version 5 --define DEBUG --define CI --feature ExistentialAny \
             --feature StrictMemorySafety --can-import Core",
        );
        assert_eq!(conditions.for_the_finder(None), told);
    }

    #[test]
    fn the_language_version_is_the_newest_named_that_the_compiler_has() {
        for (named, tools, version) in [
            (r#"["5", "6"]"#, "6.2.0", "6"),
            (r#"["5", "7"]"#, "6.2.0", "5"),
            (r#"["4.2"]"#, "5.9.0", "4.2"),
            ("null", "5.9.0", "5"),
            ("null", "6.0.0", "6"),
        ] {
            let package = manifest(&format!(
                r#"{{"swiftLanguageVersions": {named}, "toolsVersion": {{"_version": "{tools}"}}}}"#
            ));
            assert_eq!(language(&package, 6), version, "{named} {tools}");
        }
    }

    #[test]
    fn a_target_names_the_xcframeworks_it_uses_in_this_build() {
        let package = manifest(
            r#"{"targets": [
                {"name": "Fetched", "type": "binary", "url": "https://a.b/F.xcframework.zip"},
                {"name": "Here", "type": "binary", "path": "Here.xcframework"},
                {"name": "Tool", "type": "binary", "path": "Tool.artifactbundle"},
                {"name": "Unused", "type": "binary", "path": "Unused.xcframework"},
                {"name": "Both", "type": "binary", "path": "Both", "url": "https://a.b/B.xcframework"},
                {"name": "Code", "type": "regular", "path": "Code.xcframework"},
                {"name": "A", "type": "regular", "dependencies": [
                    {"byName": ["Fetched", null]}, {"byName": ["Tool", null]},
                    {"byName": ["Both", null]}, {"byName": ["Code", null]},
                    {"byName": ["Here", {"platformNames": ["macos"]}]}]}]}"#,
        );
        let on_linux = of(&package, on_linux(&[]));
        assert_eq!(on_linux["A"].frameworks, ["Fetched", "Both"]);
        let no_resources = "-DSWIFT_MODULE_RESOURCE_BUNDLE_UNAVAILABLE".to_owned();
        assert!(on_linux["A"].arguments.contains(&no_resources));
    }

    #[test]
    fn an_xcode_targets_conditions_are_its_debug_settings() {
        let target = Target {
            id: String::new(),
            name: "Shop".to_owned(),
            module: "Shop".to_owned(),
            kind: Kind::App,
            platforms: BTreeSet::new(),
            deployment: BTreeMap::new(),
            swift_version: Some("5.0".to_owned()),
            compilation_conditions: "DEBUG BETA $(OTHERS)".to_owned(),
            default_isolation: "MainActor".to_owned(),
            other_swift_flags: "-D EXTRA -Xfrontend -warn-long -DMORE".to_owned(),
            tests: None,
            products: vec!["Alamofire".to_owned()],
            sources: Sources::default(),
        };
        let kit = ["Kit".to_owned()];
        let on_a_mac = of_xcode(&target, Platform::MacOs, &kit, &[]);
        assert_eq!(
            on_a_mac.arguments,
            words("-swift-version 5 -DDEBUG -DBETA -D EXTRA -DMORE")
        );
        assert_eq!(on_a_mac.modules, ["Kit", "Alamofire"]);
        assert!(on_a_mac.on_main_actor);
        let given = [
            "SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI $(inherited)".to_owned(),
            "SWIFT_VERSION=6.2".to_owned(),
            "OTHER_SWIFT_FLAGS=".to_owned(),
        ];
        let in_a_simulator = of_xcode(&target, Platform::Ios, &kit, &given);
        assert_eq!(in_a_simulator.arguments[..2], ["-target", SIMULATOR]);
        assert_eq!(
            in_a_simulator.arguments[2..],
            words("-swift-version 6 -DCI -DDEBUG -DBETA")
        );
        assert_eq!(in_a_simulator.piece_by_piece()[..2], ["--simulator", "iOS"]);
        assert_eq!(language_mode("4.2"), "4.2");
        let said_nothing = Target {
            swift_version: None,
            compilation_conditions: String::new(),
            default_isolation: "nonisolated".to_owned(),
            other_swift_flags: String::new(),
            ..target
        };
        let on_a_mac = of_xcode(&said_nothing, Platform::MacOs, &[], &[]);
        assert_eq!(on_a_mac.arguments, Vec::<String>::new());
        assert!(!on_a_mac.on_main_actor);
    }

    #[test]
    fn a_target_can_import_what_it_depends_on_in_this_build() {
        let dependencies = r#"
            {"byName": ["Core", null]},
            {"target": ["Mac", {"platformNames": ["macos"]}]},
            {"product": ["NIOCore", "swift-nio", null, null]},
            {"product": ["Linux", "linux", null, {"platformNames": ["linux"]}]},
            {"target": ["Extra", {"platformNames": [], "traits": ["Three"]}]},
            "Unread", {}, {"byName": "Unread"}, {"byName": []}"#;
        assert_eq!(
            of_a("", dependencies, on_linux(&[])).modules,
            ["Core", "NIOCore", "Linux"]
        );
    }

    /// What the compiler prints for the same arguments is kept, and what it can't take, or can't
    /// be kept, is told argument by argument.
    #[test]
    fn the_configuration_the_compiler_prints_is_asked_for_once() {
        let held = crate::scratch::Scratch::new("printed").unwrap_or_else(|e| panic!("{e}"));
        let with = |line: &str| Conditions {
            arguments: words(line),
            ..Conditions::default()
        };
        let unknown = with("-no-such-flag -DCI");
        assert_eq!(
            unknown.for_the_finder(Some(held.path())),
            words("--define CI")
        );
        let known = with("-DCI");
        let nowhere = held.path().join("none");
        assert_eq!(
            known.for_the_finder(Some(&nowhere)),
            words("--define CI"),
            "there's nowhere to keep it"
        );
        let options = known.for_the_finder(Some(held.path()));
        let printed = Command::new("swiftc")
            .args([
                "-frontend",
                "-parse",
                "-print-static-build-config",
                "/dev/null",
            ])
            .output();
        // Swift 6.2's compiler prints none.
        if printed.is_ok_and(|printed| printed.stdout.starts_with(b"{")) {
            assert_eq!(options[0], "--build-config");
            let file = &options[1];
            assert!(std::fs::write(file, "kept").is_ok());
            assert_eq!(known.for_the_finder(Some(held.path())), options);
            assert_eq!(std::fs::read(file).ok(), Some(b"kept".to_vec()));
        } else {
            assert_eq!(options, words("--define CI"));
        }
    }

    #[test]
    fn only_a_package_the_tools_can_read_has_conditions() {
        let held = crate::scratch::Scratch::new("none").unwrap_or_else(|e| panic!("{e}"));
        let said = |read: io::Result<_>| read.err().map(|error| error.to_string());
        let failed = said(read(held.path(), on_linux(&[]))).unwrap_or_default();
        assert!(
            failed.starts_with("swift package dump-package failed: "),
            "{failed}"
        );
        let manifest = "// swift-tools-version:5.9\nimport PackageDescription\n\
                        let package = Package(name: \"P\", targets: [.target(name: \"A\")])\n";
        assert!(std::fs::write(held.path().join("Package.swift"), manifest).is_ok());
        let of_a = read(held.path(), on_linux(&[])).unwrap_or_else(|e| panic!("{e}"));
        assert!(of_a.contains_key("A"));
        let build = held.path().join(".build");
        assert!(std::fs::remove_dir_all(&build).is_ok());
        assert!(std::fs::write(&build, "").is_ok());
        assert!(said(read(held.path(), on_linux(&[]))).is_some());
    }
}
