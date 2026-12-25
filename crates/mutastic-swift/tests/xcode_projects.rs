//! Xcode projects and workspaces read from the files of real projects (the corpus's, at their
//! pins; `tests/fixtures/xcode/NOTICE` has each one's licence) and one made by hand after
//! IceCubesApp's shape: what each scheme tests, where, for which platforms, and the Xcode that
//! saved it.

mod common;

use std::path::{Path, PathBuf};

use mutastic_swift::project::xcode::pbxproj::{Kind, Platform, XcodeVersion};
use mutastic_swift::project::xcode::{self, Holder, Unchosen, Xcode};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/xcode")
        .join(name)
}

/// The workspace or project in the fixture `name`, read.
fn read(name: &str) -> Xcode {
    let opened = xcode::open(&fixture(name)).unwrap_or_else(|| panic!("{name}: no project"));
    Xcode::read(&opened).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The test targets scheme `scheme` runs, by name, with the platforms of each in a project.
fn tested(xcode: &Xcode, scheme: &str) -> Vec<(String, Vec<Platform>)> {
    let found = xcode
        .scheme(scheme)
        .unwrap_or_else(|| panic!("no scheme {scheme}"));
    xcode
        .tests(found, None)
        .into_iter()
        .map(|tests| {
            let platforms = match tests.holder {
                Holder::Project { target, .. } => target.platforms.iter().copied().collect(),
                Holder::Package { .. } => Vec::new(),
            };
            (tests.name.to_owned(), platforms)
        })
        .collect()
}

fn names(xcode: &Xcode) -> Vec<&str> {
    xcode
        .schemes
        .iter()
        .map(|found| found.scheme.name.as_str())
        .collect()
}

#[test]
fn a_workspace_is_opened_over_its_projects() {
    let kingfisher = read("kingfisher");
    assert!(kingfisher.opened.ends_with("Kingfisher.xcworkspace"));
    assert_eq!(kingfisher.projects.len(), 2);
    assert_eq!(names(&kingfisher), ["Kingfisher", "Kingfisher-Demo"]);
    let [(name, platforms)] = tested(&kingfisher, "Kingfisher")
        .try_into()
        .unwrap_or_else(|all: Vec<_>| panic!("{all:?}"));
    assert_eq!(name, "KingfisherTests");
    assert_eq!(platforms.len(), 5);
    assert!(tested(&kingfisher, "Kingfisher-Demo").is_empty());
}

#[test]
fn a_test_target_knows_what_it_tests_and_where_it_runs() {
    let kingfisher = read("kingfisher");
    let target = kingfisher
        .projects
        .values()
        .flat_map(|project| &project.targets)
        .find(|target| target.name == "KingfisherTests")
        .unwrap_or_else(|| panic!("no KingfisherTests"));
    assert_eq!(target.kind, Kind::UnitTests);
    assert_eq!(target.swift_version.as_deref(), Some("5.0"));
    assert_eq!(
        target.deployment.get(&Platform::MacOs).map(String::as_str),
        Some("14.0")
    );
    let project = kingfisher
        .projects
        .values()
        .find(|project| project.target(&target.id).is_some())
        .unwrap_or_else(|| panic!("no project"));
    let under_test = target.tests.as_deref().and_then(|id| project.target(id));
    assert_eq!(under_test.map(|t| t.name.as_str()), Some("Kingfisher"));

    let countries = read("clean-architecture-swiftui");
    assert_eq!(
        tested(&countries, "CountriesSwiftUI"),
        [("UnitTests".to_owned(), vec![Platform::Ios])]
    );
}

#[test]
fn a_scheme_with_a_test_plan_runs_the_plans_targets() {
    let alamofire = read("alamofire");
    assert_eq!(alamofire.schemes.len(), 7);
    assert_eq!(alamofire.plans.len(), 5);
    assert_eq!(
        tested(&alamofire, "Alamofire macOS"),
        [("Alamofire macOS Tests".to_owned(), vec![Platform::MacOs])]
    );
    assert_eq!(
        tested(&alamofire, "Alamofire watchOS"),
        [(
            "Alamofire watchOS Tests".to_owned(),
            vec![Platform::WatchOs]
        )]
    );
    assert!(!Platform::WatchOs.runs_tests());
}

#[test]
fn settings_from_configuration_files_are_read() {
    let netnewswire = read("netnewswire");
    let mac = tested(&netnewswire, "NetNewsWire");
    assert_eq!(mac.len(), 13, "{mac:?}");
    assert!(mac.contains(&("NetNewsWireTests".to_owned(), vec![Platform::MacOs])));
    assert_eq!(
        tested(&netnewswire, "NetNewsWire-iOS"),
        [("NetNewsWire-iOSTests".to_owned(), vec![Platform::Ios])]
    );
    let target = netnewswire
        .projects
        .values()
        .flat_map(|project| &project.targets)
        .find(|target| target.name == "NetNewsWireTests")
        .unwrap_or_else(|| panic!("no NetNewsWireTests"));
    assert_eq!(target.swift_version.as_deref(), Some("6.2"));
    assert_eq!(
        target.deployment.get(&Platform::MacOs).map(String::as_str),
        Some("15.0")
    );

    let home = read("home-assistant");
    assert_eq!(home.schemes.len(), 20);
    let project = home.projects.values().next();
    assert_eq!(project.map(|project| project.packages.len()), Some(27));
    let unit = tested(&home, "Tests-Unit");
    let unit_names: Vec<&str> = unit.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(unit_names, ["Tests-App", "Tests-Shared", "HAAPITests"]);
    assert_eq!(unit[0].1, [Platform::Ios]);
}

#[test]
fn a_package_s_tests_are_held_by_its_directory() {
    let feed = read("local-ios-packages");
    let found = feed.scheme("Feed").unwrap_or_else(|| panic!("no scheme"));
    let tests = feed.tests(found, None);
    let held: Vec<(&str, bool)> = tests
        .iter()
        .map(|tests| (tests.name, matches!(tests.holder, Holder::Package { .. })))
        .collect();
    assert_eq!(held, [("FeedTests", false), ("TimelineTests", true)]);
    let Holder::Package { directory } = &tests[1].holder else {
        panic!("{tests:?}");
    };
    assert!(directory.ends_with("local-ios-packages/Packages/Timeline"));
    let project = feed.projects.values().next();
    assert_eq!(project.map(|project| project.packages.len()), Some(3));
}

#[test]
fn a_project_saved_by_a_newer_xcode_is_named_when_its_build_fails() {
    let rectangle = read("rectangle");
    let found = rectangle
        .scheme("Rectangle")
        .unwrap_or_else(|| panic!("no scheme"));
    let saved = rectangle.saved_by(found);
    assert_eq!(
        saved.map(|version| version.to_string()).as_deref(),
        Some("27.0")
    );
    let installed = XcodeVersion::of_xcodebuild("Xcode 26.6\nBuild version 17G5")
        .unwrap_or_else(|| panic!("no version"));
    let said = xcode::too_old(saved, installed).unwrap_or_default();
    assert!(
        said.contains("saved by Xcode 27.0, newer than this Mac's Xcode 26.6"),
        "{said}"
    );
    let feed = read("local-ios-packages");
    let found = feed.scheme("Feed").unwrap_or_else(|| panic!("no scheme"));
    assert_eq!(xcode::too_old(feed.saved_by(found), installed), None);
}

/// The Swift files of a target, by its project's paths: Kingfisher lists each in its Sources
/// phase, through its groups. Every path the corpus's projects resolve to is a file at its pin.
#[test]
fn a_targets_listed_sources_are_found_through_its_groups() {
    let kingfisher = read("kingfisher");
    let framework = kingfisher
        .projects
        .values()
        .flat_map(|project| &project.targets)
        .find(|target| target.name == "Kingfisher")
        .unwrap_or_else(|| panic!("no Kingfisher target"));
    assert_eq!(framework.sources.listed.len(), 71);
    assert!(framework.sources.folders.is_empty());
    assert!(
        framework
            .sources
            .listed
            .iter()
            .all(|path| path.starts_with("Sources")
                && path.extension().is_some_and(|e| e == "swift")),
        "{:?}",
        framework.sources.listed
    );
    assert!(
        framework
            .sources
            .listed
            .contains(&PathBuf::from("Sources/Cache/ImageCache.swift"))
    );
}

/// A folder Xcode keeps in step with the disk holds every Swift file under it that's the target's:
/// not those its exceptions leave out, and with those another folder's exceptions add.
#[test]
fn a_synchronized_folders_files_are_the_targets_but_its_exceptions() {
    let shop = read("synced-folders");
    let directory = fixture("synced-folders");
    let project = shop
        .projects
        .values()
        .next()
        .unwrap_or_else(|| panic!("no project"));
    let files = |name: &str| -> Vec<PathBuf> {
        project
            .targets
            .iter()
            .find(|target| target.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .sources
            .files(&directory)
    };
    assert_eq!(
        files("Shop"),
        [
            PathBuf::from("Shop/Cart/Cart.swift"),
            PathBuf::from("Shop/Shared.swift"),
            PathBuf::from("Shop/Shop.swift"),
        ]
    );
    assert_eq!(
        files("ShopTests"),
        [
            PathBuf::from("ShopTests/CartTests.swift"),
            PathBuf::from("Shop/Shared.swift"),
        ]
    );
}

/// A run's scheme is the only one with tests for macOS or iOS, its platform macOS where it can be;
/// with several, or one named that isn't there, none is chosen, and the candidates are named.
#[test]
fn a_scheme_is_chosen_when_only_one_can_run() {
    let kingfisher = read("kingfisher");
    let chosen = kingfisher
        .choose(None)
        .unwrap_or_else(|unchosen| panic!("{unchosen:?}"));
    assert_eq!(chosen.found.scheme.name, "Kingfisher");
    assert_eq!(chosen.platform, Platform::MacOs);
    let tested: Vec<&str> = kingfisher
        .tested(&chosen)
        .iter()
        .map(|(_, target)| target.name.as_str())
        .collect();
    assert_eq!(tested, ["Kingfisher"]);

    let countries = read("clean-architecture-swiftui");
    let chosen = countries
        .choose(None)
        .unwrap_or_else(|unchosen| panic!("{unchosen:?}"));
    assert_eq!(chosen.platform, Platform::Ios);

    let alamofire = read("alamofire");
    assert_eq!(
        alamofire.choose(None).err(),
        Some(Unchosen::Several {
            candidates: vec!["Alamofire iOS".to_owned(), "Alamofire macOS".to_owned()]
        })
    );
    let chosen = alamofire
        .choose(Some("Alamofire macOS"))
        .unwrap_or_else(|unchosen| panic!("{unchosen:?}"));
    assert_eq!(chosen.platform, Platform::MacOs);
    assert!(matches!(
        alamofire.choose(Some("Alamofire watchOS")),
        Err(Unchosen::NotThere { .. })
    ));
}

/// A macOS app whose tests run inside it (its `TEST_HOST`): the scheme mutates the app. Read from
/// a directory given as it's typed, `.` or a relative path, its files are kept by their whole
/// paths, since its tests run in a directory of xcodebuild's: from a relative one, the coverage
/// pass's records went nowhere, and every mutant was one no test reaches.
#[test]
fn an_app_hosted_projects_paths_are_whole_from_a_relative_directory() {
    let hosted = read("hosted");
    let found = hosted
        .scheme("Hosted")
        .unwrap_or_else(|| panic!("no scheme"));
    assert_eq!(
        tested(&hosted, "Hosted"),
        [("HostedTests".to_owned(), vec![Platform::MacOs])]
    );
    let chosen = hosted
        .choose(None)
        .unwrap_or_else(|unchosen| panic!("{unchosen:?}"));
    let mutated: Vec<(&str, &Kind)> = hosted
        .tested(&chosen)
        .iter()
        .map(|(_, target)| (target.name.as_str(), &target.kind))
        .collect();
    assert_eq!(mutated, [("Hosted", &Kind::App)]);
    assert_eq!(found.scheme.name, "Hosted");

    // `cargo test` runs in the crate's directory.
    let relative = Path::new("tests/fixtures/xcode/hosted");
    let project = mutastic_swift::run::xcode::read("tests/fixtures/xcode/hosted", relative)
        .unwrap_or_else(|| panic!("no project"))
        .unwrap_or_else(|failure| panic!("{failure:?}"));
    assert!(
        project.workspace.is_absolute(),
        "{}",
        project.workspace.display()
    );
    assert!(
        project.mutastic_dir().is_absolute(),
        "{}",
        project.mutastic_dir().display()
    );
    assert_eq!(project.given, "tests/fixtures/xcode/hosted");
    assert!(
        project
            .roots
            .contains(&PathBuf::from("Hosted/Shipping.swift")),
        "{:?}",
        project.roots
    );
}

/// The module each target builds, as a probe imports it: Alamofire's `Alamofire macOS` builds
/// `Alamofire`, its `PRODUCT_NAME`.
#[test]
fn a_target_builds_the_module_its_product_names() {
    let module = |xcode: &Xcode, name: &str| -> String {
        xcode
            .projects
            .values()
            .flat_map(|project| &project.targets)
            .find(|target| target.name == name)
            .map(|target| target.module.clone())
            .unwrap_or_else(|| panic!("no target {name}"))
    };
    assert_eq!(module(&read("kingfisher"), "Kingfisher"), "Kingfisher");
    assert_eq!(module(&read("alamofire"), "Alamofire macOS"), "Alamofire");
    assert_eq!(
        module(&read("clean-architecture-swiftui"), "CountriesSwiftUI"),
        "CountriesSwiftUI"
    );
}

/// An Xcode project's test targets are the run's, each depending on the target it tests, so its
/// probes and suggested tests have a place.
#[test]
fn an_xcode_projects_test_targets_test_what_their_scheme_mutates() {
    let workspace = fixture("kingfisher");
    let project = mutastic_swift::run::xcode::read("kingfisher", &workspace)
        .unwrap_or_else(|| panic!("no project"))
        .unwrap_or_else(|failure| panic!("{failure:?}"));
    let tests: Vec<(&str, &[String])> = project
        .ext
        .tests
        .iter()
        .map(|target| (target.name.as_str(), target.depends_on.as_slice()))
        .collect();
    assert_eq!(tests, [("KingfisherTests", &["Kingfisher".to_owned()][..])]);
    assert!(
        project.ext.tests[0].sources.contains(&PathBuf::from(
            "Tests/KingfisherTests/ImageCacheTests.swift"
        )),
        "{:?}",
        project.ext.tests[0].sources
    );
    let xcode = project.ext.xcode.unwrap_or_else(|| panic!("not Xcode's"));
    assert_eq!(xcode.module("Kingfisher"), "Kingfisher");
}

/// A workspace that holds a project from outside its own directory: a run there stops, and the
/// project's files, which the copy of the workspace's directory hasn't got, stay as they are.
#[test]
fn a_workspace_over_a_project_outside_it_is_refused_with_its_files_untouched() {
    let held =
        mutastic_swift::scratch::Scratch::new("outside").unwrap_or_else(|error| panic!("{error}"));
    let app = held.path().join("App");
    mutastic_swift::project::copy::copy_package(&fixture("hosted"), &app)
        .unwrap_or_else(|error| panic!("{error}"));
    let workspace = held.path().join("Top/Top.xcworkspace");
    std::fs::create_dir_all(&workspace).unwrap_or_else(|error| panic!("{error}"));
    let contents = "<Workspace version = \"1.0\">\n   <FileRef location = \
                    \"group:../App/Hosted.xcodeproj\"></FileRef>\n</Workspace>\n";
    std::fs::write(workspace.join("contents.xcworkspacedata"), contents)
        .unwrap_or_else(|error| panic!("{error}"));
    let sources = || {
        ["Hosted/Shipping.swift", "HostedTests/ShippingTests.swift"]
            .map(|file| std::fs::read(app.join(file)).unwrap_or_else(|error| panic!("{error}")))
    };
    let before = sources();
    let output = common::mutastic()
        .args(["run", "."])
        // Any file does: the run stops before it looks for a site.
        .env(
            "MUTASTIC_SWIFT_SYNSITES",
            env!("CARGO_BIN_EXE_mutastic-swift"),
        )
        .current_dir(held.path().join("Top"))
        .output()
        .unwrap_or_else(|error| panic!("{error}"));
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{errors}");
    assert!(
        errors.contains("all the code these tests test is outside this directory, ../App/Hosted/"),
        "{errors}"
    );
    assert_eq!(sources(), before);
}
