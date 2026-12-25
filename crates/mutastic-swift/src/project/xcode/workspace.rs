//! A workspace's `contents.xcworkspacedata`: the projects it holds, each by where it is, in groups
//! that may add to the path.

use std::path::{Path, PathBuf};

use super::xml::{self, Element};

/// The projects, `.xcodeproj`, that a workspace at `workspace` holds, from `text`, its contents:
/// each path from the workspace's own directory, unless it's absolute.
pub fn projects(workspace: &Path, text: &str) -> Result<Vec<PathBuf>, String> {
    let root = xml::parse(text)?;
    if root.name != "Workspace" {
        return Err(format!("its root is <{}>, not <Workspace>", root.name));
    }
    let directory = workspace.parent().unwrap_or(Path::new(""));
    let mut found = Vec::new();
    collect(&root, directory, directory, &mut found);
    Ok(found)
}

/// Each file reference in the workspace's `text`, as it's written, with where it points, from the
/// workspace's own `directory`.
pub fn locations(directory: &Path, text: &str) -> Result<Vec<(String, PathBuf)>, String> {
    fn within(element: &Element, here: &Path, top: &Path, found: &mut Vec<(String, PathBuf)>) {
        for child in &element.children {
            let Some(location) = child.attribute("location") else {
                continue;
            };
            let Some(path) = located(location, here, top) else {
                continue;
            };
            if child.name == "Group" {
                within(child, &path, top, found);
            } else {
                found.push((location.to_owned(), path));
            }
        }
    }
    let mut found = Vec::new();
    within(&xml::parse(text)?, directory, directory, &mut found);
    Ok(found)
}

/// The projects under `element`, its group's directory `here`.
fn collect(element: &Element, here: &Path, top: &Path, found: &mut Vec<PathBuf>) {
    for child in &element.children {
        let Some(location) = child.attribute("location") else {
            continue;
        };
        let Some(path) = located(location, here, top) else {
            continue;
        };
        match child.name.as_str() {
            "Group" => collect(child, &path, top, found),
            "FileRef"
                if path
                    .extension()
                    .is_some_and(|extension| extension == "xcodeproj") =>
            {
                found.push(path);
            }
            _ => {}
        }
    }
}

/// Where `location`, `group:A/B.xcodeproj`, `container:…`, `absolute:…` or `self:`, points, from
/// the group's directory `here` and the workspace's `top`.
fn located(location: &str, here: &Path, top: &Path) -> Option<PathBuf> {
    let (kind, path) = location.split_once(':')?;
    match kind {
        "group" => Some(here.join(path)),
        "container" => Some(top.join(path)),
        "absolute" => Some(PathBuf::from(path)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_project_through_its_groups() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<Workspace version = "1.0">
   <FileRef location = "group:Shop.xcodeproj"></FileRef>
   <Group location = "group:Modules" name = "Modules">
      <FileRef location = "group:Cart/Cart.xcodeproj"></FileRef>
      <FileRef location = "group:README.md"></FileRef>
   </Group>
   <FileRef location = "container:Tools/Tools.xcodeproj"></FileRef>
   <FileRef location = "self:"></FileRef>
</Workspace>"#;
        let found = projects(Path::new("apps/Shop.xcworkspace"), text)
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            found,
            [
                PathBuf::from("apps/Shop.xcodeproj"),
                PathBuf::from("apps/Modules/Cart/Cart.xcodeproj"),
                PathBuf::from("apps/Tools/Tools.xcodeproj"),
            ]
        );
        let located: Vec<(String, PathBuf)> = [
            ("group:Shop.xcodeproj", "apps/Shop.xcodeproj"),
            (
                "group:Cart/Cart.xcodeproj",
                "apps/Modules/Cart/Cart.xcodeproj",
            ),
            ("group:README.md", "apps/Modules/README.md"),
            (
                "container:Tools/Tools.xcodeproj",
                "apps/Tools/Tools.xcodeproj",
            ),
        ]
        .map(|(written, path)| (written.to_owned(), PathBuf::from(path)))
        .into();
        assert_eq!(locations(Path::new("apps"), text), Ok(located));
        assert!(locations(Path::new("apps"), "no XML").is_err());
    }
}
