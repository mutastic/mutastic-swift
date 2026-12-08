//! The `xcodebuild` command lines a run of an Xcode project makes, as data: `build-for-testing`
//! once, with every mutant in, then `test-without-building` from the `.xctestrun` it writes, with
//! `-only-testing` for each test a mutant's run needs. Built here, run on a Mac; what they print is
//! read elsewhere.
//!
//! From the corpus survey: a Swift Testing test is named with its `()`, or `-only-testing` runs
//! nothing and Xcode says it succeeded (A2), while an XCTest method is named without; iOS runs
//! with parallel testing off, as Xcode's clones take minutes and gigabytes (A7); and every name is
//! passed whole, as Alamofire's have spaces in them (A8).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::project::xcode::pbxproj::Platform;
use crate::runner::Library;

/// Where the tests run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// This Mac.
    MacOs,
    /// A simulator, by the name and OS `simctl` lists it with.
    Simulator { name: String, os: Option<String> },
    /// A simulator, by its UDID, once one is chosen and booted.
    SimulatorId(String),
}

impl Destination {
    /// The destination for tests on `platform`, or why there's none: mutastic runs tests on macOS
    /// and in the iOS Simulator, and refuses the rest by name. `simulator` is the iOS Simulator's
    /// device, by name, for iOS.
    pub fn for_platform(platform: Platform, simulator: &str) -> Result<Self, String> {
        match platform {
            Platform::MacOs => Ok(Self::MacOs),
            Platform::Ios => Ok(Self::Simulator {
                name: simulator.to_owned(),
                os: None,
            }),
            other => Err(format!(
                "mutastic runs tests on macOS and in the iOS Simulator, and the tests are for \
                 {other}: choose a scheme whose tests are for macOS or iOS"
            )),
        }
    }

    /// `-destination`'s value: `platform=macOS`, `platform=iOS Simulator,name=iPhone 17,OS=26.0`
    /// or `platform=iOS Simulator,id=…`.
    pub fn argument(&self) -> String {
        match self {
            Self::MacOs => "platform=macOS".to_owned(),
            Self::Simulator { name, os } => {
                let mut said = format!("platform=iOS Simulator,name={name}");
                if let Some(os) = os {
                    said.push_str(&format!(",OS={os}"));
                }
                said
            }
            Self::SimulatorId(id) => format!("platform=iOS Simulator,id={id}"),
        }
    }

    /// Whether it's a simulator, where tests run one clone at a time.
    pub fn is_simulator(&self) -> bool {
        !matches!(self, Self::MacOs)
    }
}

/// What's built: a workspace or a project, by its path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Container {
    Workspace(PathBuf),
    Project(PathBuf),
}

impl Container {
    /// The container at `path`, by its extension.
    pub fn at(path: &Path) -> Self {
        if path.extension().is_some_and(|e| e == "xcworkspace") {
            Self::Workspace(path.to_path_buf())
        } else {
            Self::Project(path.to_path_buf())
        }
    }

    fn arguments(&self) -> [OsString; 2] {
        match self {
            Self::Workspace(path) => ["-workspace".into(), path.into()],
            Self::Project(path) => ["-project".into(), path.into()],
        }
    }
}

/// Settings every build of mutastic's makes: no signing, which a copy of someone's project can't
/// do, and no index, which nothing reads.
pub const SETTINGS: &[&str] = &[
    "CODE_SIGNING_ALLOWED=NO",
    "CODE_SIGNING_REQUIRED=NO",
    "CODE_SIGN_IDENTITY=",
    "COMPILER_INDEX_STORE_ENABLE=NO",
];

/// One build of the tests, every mutant in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    pub container: Container,
    pub scheme: String,
    pub destination: Destination,
    /// Where Xcode builds: in mutastic's own folder, never the person's DerivedData.
    pub derived_data: PathBuf,
    /// `-testPlan`, when the scheme has several.
    pub test_plan: Option<String>,
    /// The person's own arguments for the build, after `--`.
    pub given: Vec<String>,
}

impl Build {
    /// `xcodebuild`'s arguments for `build-for-testing`.
    pub fn arguments(&self) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = vec!["build-for-testing".into()];
        arguments.extend(self.container.arguments());
        arguments.extend(["-scheme".into(), self.scheme.clone().into()]);
        arguments.extend(["-destination".into(), self.destination.argument().into()]);
        arguments.extend(["-derivedDataPath".into(), self.derived_data.clone().into()]);
        if let Some(plan) = &self.test_plan {
            arguments.extend(["-testPlan".into(), plan.into()]);
        }
        arguments.extend(SETTINGS.iter().map(OsString::from));
        arguments.extend(self.given.iter().map(OsString::from));
        arguments
    }

    /// Where `build-for-testing` writes its `.xctestrun`: in the derived data's
    /// `Build/Products`, one a scheme, plan and destination.
    pub fn products(&self) -> PathBuf {
        self.derived_data.join("Build").join("Products")
    }
}

/// A test, for `-only-testing` and `-skip-testing`: its target, the suites or class it's in,
/// its name, and its library, which decides how its name is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub target: String,
    /// The suites a Swift Testing test is in, outer first, or an XCTest method's class; none for a
    /// Swift Testing test at the top level.
    pub suites: Vec<String>,
    pub name: String,
    pub library: Library,
}

impl Test {
    /// Its identifier: `Target/Suite/test()` for Swift Testing, with the `()` it must have (A2),
    /// and `Target/Class/testName` for XCTest, which must not.
    pub fn identifier(&self) -> String {
        let name = match self.library {
            Library::SwiftTesting if self.name.ends_with(')') => self.name.clone(),
            Library::SwiftTesting => format!("{}()", self.name),
            Library::XCTest => self.name.trim_end_matches("()").to_owned(),
        };
        let mut parts = vec![self.target.as_str()];
        parts.extend(self.suites.iter().map(String::as_str));
        parts.push(&name);
        parts.join("/")
    }
}

/// One run of some tests, from the build's `.xctestrun`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub xctestrun: PathBuf,
    pub destination: Destination,
    /// The tests to run; none for every test the plan has.
    pub only: Vec<Test>,
    /// Where the run's result bundle goes, for `xcresulttool` to read. What else the run writes,
    /// its logs and its coverage, goes beside it.
    pub result_bundle: PathBuf,
    /// Where xcodebuild runs: the copy, never the person's own project, so a test that starts
    /// where xcodebuild does writes there.
    pub directory: PathBuf,
}

impl Run {
    /// `xcodebuild`'s arguments for `test-without-building`. Parallel testing is off: on a
    /// simulator it clones the device for each worker (A7), and on a Mac it runs a test's process
    /// alongside others, where a mutant's run is one at a time already. No diagnostics are
    /// collected after a crash, which a mutant's run makes often and which waits on each.
    pub fn arguments(&self) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = vec![
            "test-without-building".into(),
            "-xctestrun".into(),
            self.xctestrun.clone().into(),
            "-destination".into(),
            self.destination.argument().into(),
            "-parallel-testing-enabled".into(),
            "NO".into(),
            "-collect-test-diagnostics".into(),
            "never".into(),
            "-resultBundlePath".into(),
            self.result_bundle.clone().into(),
            "-derivedDataPath".into(),
            self.derived_data().into(),
        ];
        arguments.extend(
            self.only
                .iter()
                .map(|test| format!("-only-testing:{}", test.identifier()).into()),
        );
        arguments
    }

    /// Where the run's logs and coverage go: beside its result bundle, in mutastic's own folder.
    /// Without `-derivedDataPath`, Xcode makes a folder for every run in the person's own
    /// DerivedData, one a mutant, never removed.
    fn derived_data(&self) -> PathBuf {
        self.result_bundle
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join("derived-data")
    }
}

/// `-enumerate-tests`' run: every test the build has, listed to `output` as JSON, run by none.
pub fn enumerate(xctestrun: &Path, destination: &Destination, output: &Path) -> Vec<OsString> {
    vec![
        "test-without-building".into(),
        "-xctestrun".into(),
        xctestrun.into(),
        "-destination".into(),
        destination.argument().into(),
        "-enumerate-tests".into(),
        "-test-enumeration-format".into(),
        "json".into(),
        "-test-enumeration-output-path".into(),
        output.into(),
    ]
}

/// `arguments` as a person would type them after `xcodebuild`, each quoted where a shell needs it,
/// for a command a message offers.
pub fn shown(arguments: &[OsString]) -> String {
    let words: Vec<String> = arguments
        .iter()
        .map(|argument| tastic_output::untrusted::shell_word(&argument.to_string_lossy()))
        .collect();
    format!("xcodebuild {}", words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(arguments: &[OsString]) -> Vec<String> {
        arguments
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_swift_testing_test_has_its_parentheses_and_an_xctest_method_none() {
        let test = |library, suites: &[&str], name: &str| Test {
            target: "Alamofire macOS Tests".to_owned(),
            suites: suites.iter().map(|suite| (*suite).to_owned()).collect(),
            name: name.to_owned(),
            library,
        };
        assert_eq!(
            test(
                Library::SwiftTesting,
                &["Pricing", "Discounts"],
                "bigOrders"
            )
            .identifier(),
            "Alamofire macOS Tests/Pricing/Discounts/bigOrders()"
        );
        assert_eq!(
            test(Library::SwiftTesting, &[], "total(of:)").identifier(),
            "Alamofire macOS Tests/total(of:)"
        );
        assert_eq!(
            test(Library::XCTest, &["SessionTests"], "testRequest").identifier(),
            "Alamofire macOS Tests/SessionTests/testRequest"
        );
        assert_eq!(
            test(Library::XCTest, &["SessionTests"], "testRequest()").identifier(),
            "Alamofire macOS Tests/SessionTests/testRequest"
        );
    }

    #[test]
    fn the_build_is_unsigned_in_mutastics_folder_and_names_its_plan() {
        let build = Build {
            container: Container::at(Path::new("Alamofire.xcworkspace")),
            scheme: "Alamofire macOS".to_owned(),
            destination: Destination::MacOs,
            derived_data: PathBuf::from(".build/mutastic/derived-data"),
            test_plan: Some("macOS".to_owned()),
            given: vec!["SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI".to_owned()],
        };
        assert_eq!(
            words(&build.arguments()),
            [
                "build-for-testing",
                "-workspace",
                "Alamofire.xcworkspace",
                "-scheme",
                "Alamofire macOS",
                "-destination",
                "platform=macOS",
                "-derivedDataPath",
                ".build/mutastic/derived-data",
                "-testPlan",
                "macOS",
                "CODE_SIGNING_ALLOWED=NO",
                "CODE_SIGNING_REQUIRED=NO",
                "CODE_SIGN_IDENTITY=",
                "COMPILER_INDEX_STORE_ENABLE=NO",
                "SWIFT_ACTIVE_COMPILATION_CONDITIONS=CI",
            ]
        );
        assert_eq!(
            build.products(),
            PathBuf::from(".build/mutastic/derived-data/Build/Products")
        );
        assert_eq!(
            shown(&build.arguments()[..5]),
            "xcodebuild build-for-testing -workspace Alamofire.xcworkspace -scheme 'Alamofire macOS'"
        );
    }

    #[test]
    fn a_run_names_each_test_and_runs_them_one_clone_at_a_time() {
        let run = Run {
            xctestrun: PathBuf::from("P/CountriesSwiftUI_iphonesimulator26.0-arm64.xctestrun"),
            destination: Destination::Simulator {
                name: "iPhone 17".to_owned(),
                os: Some("26.0".to_owned()),
            },
            only: vec![Test {
                target: "UnitTests".to_owned(),
                suites: vec!["CountriesTests".to_owned()],
                name: "loadsCountries".to_owned(),
                library: Library::SwiftTesting,
            }],
            result_bundle: PathBuf::from("R/1.xcresult"),
            directory: PathBuf::from("copy"),
        };
        assert_eq!(
            words(&run.arguments()),
            [
                "test-without-building",
                "-xctestrun",
                "P/CountriesSwiftUI_iphonesimulator26.0-arm64.xctestrun",
                "-destination",
                "platform=iOS Simulator,name=iPhone 17,OS=26.0",
                "-parallel-testing-enabled",
                "NO",
                "-collect-test-diagnostics",
                "never",
                "-resultBundlePath",
                "R/1.xcresult",
                "-derivedDataPath",
                "R/derived-data",
                "-only-testing:UnitTests/CountriesTests/loadsCountries()",
            ]
        );
        assert!(run.destination.is_simulator());
        let listed = enumerate(
            Path::new("a.xctestrun"),
            &Destination::SimulatorId("ABCD".to_owned()),
            Path::new("tests.json"),
        );
        assert!(words(&listed).contains(&"platform=iOS Simulator,id=ABCD".to_owned()));
        assert!(words(&listed).contains(&"-enumerate-tests".to_owned()));
    }

    #[test]
    fn only_macos_and_the_ios_simulator_run_tests() {
        assert_eq!(
            Destination::for_platform(Platform::MacOs, "iPhone 17"),
            Ok(Destination::MacOs)
        );
        assert_eq!(
            Destination::for_platform(Platform::Ios, "iPhone 17").map(|d| d.argument()),
            Ok("platform=iOS Simulator,name=iPhone 17".to_owned())
        );
        for refused in [Platform::WatchOs, Platform::TvOs, Platform::VisionOs] {
            let said = Destination::for_platform(refused, "iPhone 17")
                .err()
                .unwrap_or_default();
            assert!(
                said.contains(&format!("the tests are for {refused}")),
                "{said}"
            );
        }
    }
}
