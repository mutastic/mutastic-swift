//! A scheme, `*.xcscheme`: what its test action runs. Either the testables it lists, each a test
//! target with the tests it skips or the only ones it runs, or the test plans it names, one of
//! them the default.

use super::pbxproj::XcodeVersion;
use super::xml::{self, Element};

/// A target a scheme names: by its id in a project, and the project, as `container:A.xcodeproj`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub id: String,
    pub name: String,
    pub container: String,
}

/// A test target the test action runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Testable {
    pub target: Reference,
    /// Whether the scheme lists it but leaves it out.
    pub skipped: bool,
    /// The tests it leaves out, as Xcode names them: `Suite/test()` or `Class/testName`.
    pub skipped_tests: Vec<String>,
    /// The only tests it runs, when it chooses some.
    pub selected_tests: Vec<String>,
}

/// A test plan the test action names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanReference {
    /// `container:Tests/macOS.xctestplan`.
    pub reference: String,
    pub default: bool,
}

/// A scheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scheme {
    pub name: String,
    /// `LastUpgradeVersion`: the Xcode that last saved it.
    pub last_upgrade: Option<XcodeVersion>,
    /// The configuration its test action builds, `Debug` unless it says.
    pub test_configuration: String,
    pub testables: Vec<Testable>,
    pub plans: Vec<PlanReference>,
    /// What its build action builds.
    pub builds: Vec<Reference>,
}

impl Scheme {
    /// The scheme called `name`, from `text`, its file.
    pub fn read(name: &str, text: &str) -> Result<Self, String> {
        let root = xml::parse(text)?;
        if root.name != "Scheme" {
            return Err(format!("its root is <{}>, not <Scheme>", root.name));
        }
        let test_action = root.child("TestAction");
        let testables = test_action
            .and_then(|action| action.child("Testables"))
            .map(|list| {
                list.children_named("TestableReference")
                    .filter_map(testable)
                    .collect()
            })
            .unwrap_or_default();
        let plans = test_action
            .and_then(|action| action.child("TestPlans"))
            .map(|list| {
                list.children_named("TestPlanReference")
                    .filter_map(|plan| {
                        Some(PlanReference {
                            reference: plan.attribute("reference")?.to_owned(),
                            default: plan.attribute("default") == Some("YES"),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let builds = root
            .child("BuildAction")
            .and_then(|action| action.child("BuildActionEntries"))
            .map(|entries| {
                entries
                    .children_named("BuildActionEntry")
                    .filter_map(|entry| reference(entry.child("BuildableReference")?))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            name: name.to_owned(),
            last_upgrade: root
                .attribute("LastUpgradeVersion")
                .and_then(XcodeVersion::of_upgrade_check),
            test_configuration: test_action
                .and_then(|action| action.attribute("buildConfiguration"))
                .unwrap_or("Debug")
                .to_owned(),
            testables,
            plans,
            builds,
        })
    }

    /// The test plan the test action runs unless told another: the one marked default, or the
    /// only one.
    pub fn default_plan(&self) -> Option<&PlanReference> {
        self.plans
            .iter()
            .find(|plan| plan.default)
            .or_else(|| self.plans.first().filter(|_| self.plans.len() == 1))
    }
}

fn reference(buildable: &Element) -> Option<Reference> {
    Some(Reference {
        id: buildable.attribute("BlueprintIdentifier")?.to_owned(),
        name: buildable.attribute("BlueprintName")?.to_owned(),
        container: buildable.attribute("ReferencedContainer")?.to_owned(),
    })
}

fn testable(element: &Element) -> Option<Testable> {
    let tests = |list: &str| -> Vec<String> {
        element
            .child(list)
            .map(|tests| {
                tests
                    .children_named("Test")
                    .filter_map(|test| test.attribute("Identifier"))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let selected = element.attribute("useTestSelectionWhitelist") == Some("YES");
    Some(Testable {
        target: reference(element.child("BuildableReference")?)?,
        skipped: element.attribute("skipped") == Some("YES"),
        skipped_tests: tests("SkippedTests"),
        selected_tests: if selected {
            tests("SelectedTests")
        } else {
            Vec::new()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_test_actions_testables_and_plans() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "1640" version = "1.7">
   <BuildAction>
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES">
            <BuildableReference BlueprintIdentifier = "A1" BlueprintName = "Shop" ReferencedContainer = "container:Shop.xcodeproj"/>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction buildConfiguration = "Testing">
      <TestPlans>
         <TestPlanReference reference = "container:Plans/Unit.xctestplan" default = "YES"/>
         <TestPlanReference reference = "container:Plans/UI.xctestplan"/>
      </TestPlans>
      <Testables>
         <TestableReference skipped = "NO">
            <BuildableReference BlueprintIdentifier = "B2" BlueprintName = "Shop Tests" ReferencedContainer = "container:Shop.xcodeproj"/>
            <SkippedTests><Test Identifier = "CartTests/testSlow"/></SkippedTests>
         </TestableReference>
         <TestableReference skipped = "YES" useTestSelectionWhitelist = "YES">
            <BuildableReference BlueprintIdentifier = "C3" BlueprintName = "ShopUITests" ReferencedContainer = "container:Shop.xcodeproj"/>
            <SelectedTests><Test Identifier = "Checkout/paysOnce()"/></SelectedTests>
         </TestableReference>
      </Testables>
   </TestAction>
</Scheme>"#;
        let scheme = Scheme::read("Shop", text).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            scheme.last_upgrade.map(|v| v.to_string()).as_deref(),
            Some("16.4")
        );
        assert_eq!(scheme.test_configuration, "Testing");
        assert_eq!(scheme.builds.len(), 1);
        assert_eq!(
            scheme.default_plan().map(|plan| plan.reference.as_str()),
            Some("container:Plans/Unit.xctestplan")
        );
        let [unit, ui] = scheme.testables.as_slice() else {
            panic!("{:?}", scheme.testables);
        };
        assert_eq!(unit.target.name, "Shop Tests");
        assert!(!unit.skipped);
        assert_eq!(unit.skipped_tests, ["CartTests/testSlow"]);
        assert!(ui.skipped);
        assert_eq!(ui.selected_tests, ["Checkout/paysOnce()"]);
        assert!(Scheme::read("x", "<Workspace/>").is_err());
    }
}
