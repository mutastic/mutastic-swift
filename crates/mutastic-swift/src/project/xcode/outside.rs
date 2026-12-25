//! An Xcode project's packages, files and settings outside the project's directory, named whole. A
//! project in `App` that uses `../Shared` finds nothing by that path in mutastic's copy of `App`,
//! which is in another directory. So the copy's `project.pbxproj` and workspace name each by where
//! it is: it's built from there, as it is, and only the copy has mutants.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Component, Path};
use std::{fs, io};

use super::pbxproj::Reading;
use super::plist::{self, Value};
use super::{normal, workspace};

/// Where a project is: its `.xcodeproj`'s directory, and the top of what's copied, both whole.
struct Place<'a> {
    directory: &'a Path,
    top: &'a Path,
}

impl Place<'_> {
    /// `path`, from the project's directory, whole, when it's outside what's copied.
    fn outside(&self, path: &Path) -> Option<String> {
        let whole = normal(&self.directory.join(path));
        (!whole.starts_with(self.top)).then(|| whole.to_string_lossy().into_owned())
    }
}

/// Names what the projects and workspaces in `copy` use outside `workspace`, whose copy it is, by
/// whole paths.
pub fn name_whole(workspace: &Path, copy: &Path) -> io::Result<()> {
    each(workspace, copy, &normal(workspace))
}

fn each(from: &Path, to: &Path, top: &Path) -> io::Result<()> {
    fs::read_dir(to)?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .try_for_each(|entry| in_directory(from, &entry.file_name(), &entry.path(), top))
}

/// The directory `name` of `from`, whose copy is at `path`: a project, a workspace, or one that
/// may hold them.
fn in_directory(from: &Path, name: &OsStr, path: &Path, top: &Path) -> io::Result<()> {
    let (file, change) = match path.extension().and_then(OsStr::to_str) {
        Some("xcodeproj") => (path.join("project.pbxproj"), project as Change),
        Some("xcworkspace") => (path.join("contents.xcworkspacedata"), listed as Change),
        _ => return each(&from.join(name), path, top),
    };
    let directory = &normal(from);
    let changed = fs::read_to_string(&file)
        .ok()
        .and_then(|text| change(&text, &Place { directory, top }));
    match changed {
        Some(text) => crate::project::copy::write(path, &file, &text),
        None => Ok(()),
    }
}

/// What a file says with whole paths; none when it needs none, or isn't what Xcode writes.
type Change = fn(&str, &Place<'_>) -> Option<String>;

/// The `project.pbxproj` `text`, as XML, which Xcode reads too.
fn project(text: &str, place: &Place<'_>) -> Option<String> {
    let mut file = plist::parse(text).ok()?;
    let objects = file.get("objects")?.as_dictionary()?;
    let root = objects.get(file.str("rootObject")?)?;
    let reading = Reading::new(objects, root, &|_| None);
    let changes: Vec<(String, Value)> = objects
        .iter()
        .filter_map(|(id, object)| Some((id.clone(), object_whole(id, object, &reading, place)?)))
        .collect();
    if changes.is_empty() {
        return None;
    }
    let Value::Dictionary(entries) = &mut file else {
        return None;
    };
    if let Some(Value::Dictionary(objects)) = entries.get_mut("objects") {
        objects.extend(changes);
    }
    Some(plist::xml(&file))
}

/// The object `id` with a whole path for what it names outside; none when it's as it was.
fn object_whole(
    id: &str,
    object: &Value,
    reading: &Reading<'_>,
    place: &Place<'_>,
) -> Option<Value> {
    let mut entries = object.as_dictionary()?.clone();
    match object.str("isa")? {
        "XCLocalSwiftPackageReference" => {
            let whole = place.outside(Path::new(object.str("relativePath")?))?;
            entries.insert("relativePath".to_owned(), Value::String(whole));
        }
        "XCBuildConfiguration" => {
            let settings = object.get("buildSettings")?.as_dictionary()?;
            let whole = settings_whole(settings, place)?;
            entries.insert("buildSettings".to_owned(), Value::Dictionary(whole));
        }
        _ => {
            // One in a group is found through its group's path, unless its own leaves it.
            let written = object.str("path")?;
            let own = Path::new(written);
            let leaves = own.components().any(|part| part == Component::ParentDir);
            let path = reading.path_of(id).filter(|_| leaves)?;
            let (path, tree) = match place.outside(&path) {
                Some(whole) => (whole, "<absolute>"),
                None => (normal(&path).to_string_lossy().into_owned(), "SOURCE_ROOT"),
            };
            if path == written && Some(tree) == object.str("sourceTree") {
                return None;
            }
            entries.insert("path".to_owned(), Value::String(path));
            entries.insert("sourceTree".to_owned(), Value::String(tree.to_owned()));
        }
    }
    Some(Value::Dictionary(entries))
}

/// Build settings that name a path outside, `../Shared/Info.plist` or
/// `$(SRCROOT)/../Shared/include`, each whole; none when none does.
fn settings_whole(
    settings: &BTreeMap<String, Value>,
    place: &Place<'_>,
) -> Option<BTreeMap<String, Value>> {
    let changed: BTreeMap<String, Value> = settings
        .iter()
        .map(|(key, value)| (key.clone(), setting_whole(value, place)))
        .collect();
    (changed != *settings).then_some(changed)
}

fn setting_whole(value: &Value, place: &Place<'_>) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| setting_whole(item, place))
                .collect(),
        ),
        Value::String(text) => {
            let path = [
                "$(SRCROOT)/",
                "$(PROJECT_DIR)/",
                "${SRCROOT}/",
                "${PROJECT_DIR}/",
            ]
            .iter()
            .find_map(|variable| text.strip_prefix(variable))
            .unwrap_or(text);
            path.starts_with("../")
                .then(|| place.outside(Path::new(path)))
                .flatten()
                .map_or_else(|| value.clone(), Value::String)
        }
        _ => value.clone(),
    }
}

/// The workspace's `contents.xcworkspacedata`, `text`.
fn listed(text: &str, place: &Place<'_>) -> Option<String> {
    let mut out = text.to_owned();
    for (location, path) in workspace::locations(place.directory, text).ok()? {
        if let Some(whole) = place.outside(&path) {
            let whole = whole.replace('&', "&amp;").replace('"', "&quot;");
            out = out.replace(&format!("\"{location}\""), &format!("\"absolute:{whole}\""));
        }
    }
    (out != text).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place<'static> {
        Place {
            directory: Path::new("/work/App/ios"),
            top: Path::new("/work/App"),
        }
    }

    /// Each path outside `/work/App` is whole, one that leaves the project's directory and not
    /// that is from the project's, and the rest is as it was.
    #[test]
    fn a_projects_paths_outside_are_whole() {
        let text = r#"{ rootObject = P; objects = {
            P = { isa = PBXProject; mainGroup = G; };
            G = { isa = PBXGroup; children = (A, B, C, D); sourceTree = "<group>"; };
            A = { isa = PBXGroup; children = (E); path = ../../Shared; sourceTree = "<group>"; };
            E = { isa = PBXFileReference; path = Fee.swift; sourceTree = "<group>"; };
            B = { isa = PBXFileReference; path = "../Core/A&B.swift"; sourceTree = "<group>"; };
            C = { isa = PBXFileReference; path = Own.swift; sourceTree = "<group>"; };
            D = { isa = PBXFileReference; path = ../../x.a; sourceTree = SDKROOT; };
            L = { isa = XCLocalSwiftPackageReference; relativePath = ../../Kit; };
            M = { isa = XCLocalSwiftPackageReference; relativePath = ../Modules; };
            S = { isa = XCBuildConfiguration; buildSettings = {
                INFOPLIST_FILE = "$(SRCROOT)/../../Shared/Info.plist";
                HEADER_SEARCH_PATHS = ("$(inherited)", ../../include, ../include); }; };
        }; }"#;
        let whole = project(text, &place()).unwrap_or_else(|| panic!("nothing changed"));
        let strings: Vec<&str> = whole
            .split("<string>")
            .skip(1)
            .filter_map(|rest| rest.split_once("</string>").map(|(string, _)| string))
            .filter(|string| string.contains('/') || string.contains("ROOT"))
            .collect();
        assert_eq!(
            strings,
            [
                "/work/Shared",
                "../Core/A&amp;B.swift",
                "SOURCE_ROOT",
                "../../x.a",
                "SDKROOT",
                "/work/Kit",
                "../Modules",
                "/work/include",
                "../include",
                "/work/Shared/Info.plist",
            ]
        );
        assert_eq!(whole.matches("&lt;absolute&gt;").count(), 1, "{whole}");
    }

    /// One that isn't what Xcode writes, or names nothing outside, is left as it is.
    #[test]
    fn a_project_that_needs_no_whole_path_is_as_it_was() {
        for text in [
            "{",
            "{ rootObject = P; }",
            "{ rootObject = P; objects = P; }",
            "{ objects = { P = {}; }; }",
            "{ rootObject = Q; objects = { P = {}; }; }",
            "{ rootObject = P; objects = { P = {}; }; }",
        ] {
            assert_eq!(project(text, &place()), None, "{text}");
        }
        for object in [
            "x",
            "{ isa = XCLocalSwiftPackageReference; }",
            "{ isa = XCBuildConfiguration; }",
            "{ isa = XCBuildConfiguration; buildSettings = x; }",
            "{ isa = XCBuildConfiguration; buildSettings = { A = ../B; }; }",
            "{ isa = PBXFileReference; }",
            "{ isa = PBXFileReference; path = \"../B.swift\"; sourceTree = SOURCE_ROOT; }",
        ] {
            let text = format!(
                "{{ rootObject = P; objects = {{ P = {{ isa = PBXProject; mainGroup = G; }}; \
                 G = {{ isa = PBXGroup; children = (A); sourceTree = \"<group>\"; }}; \
                 A = {object}; }}; }}"
            );
            assert_eq!(project(&text, &place()), None, "{object}");
        }
        // The same place by another path, which is put as the others are.
        let text = "{ rootObject = P; objects = { P = { isa = PBXProject; mainGroup = G; }; \
                    G = { isa = PBXGroup; children = (A); sourceTree = \"<group>\"; }; \
                    A = { isa = PBXFileReference; path = \"x/../../B.swift\"; \
                    sourceTree = SOURCE_ROOT; }; }; }";
        let whole = project(text, &place()).unwrap_or_default();
        assert!(whole.contains("<string>../B.swift</string>"), "{whole}");
    }

    /// Projects and workspaces at any depth of the copy are read, but for hidden directories, and
    /// each path is from where its own is.
    #[test]
    fn every_project_and_workspace_in_the_copy_is_named_whole() {
        let held = crate::scratch::Scratch::new("whole").unwrap_or_else(|e| panic!("{e}"));
        let (from, copy) = (held.path().join("App"), held.path().join("App/.build/copy"));
        let project = "{ rootObject = P; objects = { P = { isa = PBXProject; mainGroup = G; }; \
                       G = { isa = PBXGroup; children = (); sourceTree = \"<group>\"; }; \
                       L = { isa = XCLocalSwiftPackageReference; relativePath = ../../Kit; }; }; }";
        let workspace = "<Workspace><FileRef location = \"group:../K.xcodeproj\"/></Workspace>";
        let hidden = "<Workspace><FileRef location = \"group:../../K.xcodeproj\"/></Workspace>";
        let files = [
            ("ios/A.xcodeproj/project.pbxproj", project),
            ("B.xcworkspace/contents.xcworkspacedata", workspace),
            (".hidden/C.xcworkspace/contents.xcworkspacedata", hidden),
            ("D.xcworkspace/other", workspace),
        ];
        assert!(name_whole(&from, &copy).is_err());
        for (file, text) in files {
            let path = copy.join(file);
            let directory = path.parent().unwrap_or(&copy);
            fs::create_dir_all(directory).unwrap_or_else(|e| panic!("{e}"));
            fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        }
        fs::write(copy.join("E.xcodeproj"), project).unwrap_or_else(|e| panic!("{e}"));
        name_whole(&from, &copy).unwrap_or_else(|e| panic!("{e}"));
        let now = |at: usize| {
            fs::read_to_string(copy.join(files[at].0)).unwrap_or_else(|e| panic!("{e}"))
        };
        let outside = normal(held.path()).to_string_lossy().into_owned();
        assert!(
            now(0).contains(&format!("<string>{outside}/Kit</string>")),
            "{}",
            now(0)
        );
        assert!(
            now(1).contains(&format!("\"absolute:{outside}/K.xcodeproj\"")),
            "{}",
            now(1)
        );
        assert_eq!((now(2).as_str(), now(3).as_str()), (hidden, workspace));
    }

    #[test]
    fn a_workspaces_projects_outside_are_whole() {
        let text = r#"<Workspace version = "1.0"><Group location = "group:../In">
            <FileRef location = "group:In.xcodeproj"/></Group>
            <FileRef location = "group:../../Other/Other.xcodeproj"/></Workspace>"#;
        let whole = listed(text, &place()).unwrap_or_else(|| panic!("nothing changed"));
        assert!(
            whole.contains("\"absolute:/work/Other/Other.xcodeproj\""),
            "{whole}"
        );
        assert!(whole.contains("\"group:../In\"") && whole.contains("\"group:In.xcodeproj\""));
        let inside = r#"<Workspace><FileRef location = "group:In.xcodeproj"/></Workspace>"#;
        assert_eq!(listed(inside, &place()), None);
        assert_eq!(listed("no XML", &place()), None);
    }
}
