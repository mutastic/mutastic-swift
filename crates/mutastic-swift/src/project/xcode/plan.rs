//! A test plan, `*.xctestplan`: JSON naming the test targets it runs, each on or off, with the
//! tests it skips or the only ones it runs.

use serde_json::Value;

use super::scheme::Reference;

/// A test target in a plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTarget {
    pub target: Reference,
    /// Off in the plan: listed, and not run.
    pub enabled: bool,
    pub skipped_tests: Vec<String>,
    pub selected_tests: Vec<String>,
}

/// A test plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub targets: Vec<PlanTarget>,
}

impl Plan {
    /// The plan `text` holds.
    pub fn read(text: &str) -> Result<Self, String> {
        let plan: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let targets = plan["testTargets"]
            .as_array()
            .ok_or("it has no testTargets")?
            .iter()
            .filter_map(|entry| {
                let target = &entry["target"];
                Some(PlanTarget {
                    target: Reference {
                        id: target["identifier"].as_str()?.to_owned(),
                        name: target["name"].as_str()?.to_owned(),
                        container: target["containerPath"].as_str()?.to_owned(),
                    },
                    enabled: entry["enabled"].as_bool().unwrap_or(true),
                    skipped_tests: tests(entry, "skippedTests"),
                    selected_tests: tests(entry, "selectedTests"),
                })
            })
            .collect();
        Ok(Self { targets })
    }
}

/// The tests at `key`, each a string or an object with its `identifier`.
fn tests(entry: &Value, key: &str) -> Vec<String> {
    let Some(listed) = entry[key].as_array() else {
        return Vec::new();
    };
    listed
        .iter()
        .filter_map(|test| test.as_str().or_else(|| test["identifier"].as_str()))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_plans_targets_on_and_off() {
        let text = r#"{
  "testTargets" : [
    { "target" : { "containerPath" : "container:Shop.xcodeproj", "identifier" : "B2", "name" : "Shop Tests" },
      "skippedTests" : [ "CartTests/testSlow", { "identifier" : "Checkout/paysTwice()" } ] },
    { "enabled" : false,
      "target" : { "containerPath" : "container:Shop.xcodeproj", "identifier" : "C3", "name" : "ShopUITests" } }
  ],
  "version" : 1
}"#;
        let plan = Plan::read(text).unwrap_or_else(|error| panic!("{error}"));
        let [unit, ui] = plan.targets.as_slice() else {
            panic!("{:?}", plan.targets);
        };
        assert!(unit.enabled);
        assert_eq!(
            unit.skipped_tests,
            ["CartTests/testSlow", "Checkout/paysTwice()"]
        );
        assert!(!ui.enabled);
        assert_eq!(ui.target.name, "ShopUITests");
        assert!(Plan::read("{}").is_err());
    }
}
