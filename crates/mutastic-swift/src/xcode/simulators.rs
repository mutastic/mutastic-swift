//! The simulator an iOS run uses, from `xcrun simctl list devices available -j`: an iPhone of the
//! newest iOS the Mac has, one already booted first, so a run reuses it rather than starting
//! another (the survey's A7).

use serde_json::Value;

/// A simulator, by the UDID a destination names it with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulator {
    pub udid: String,
    pub name: String,
    /// Its iOS, `26.5`.
    pub os: String,
}

/// The iPhone simulator `listing`, `simctl`'s JSON, offers, or none when it has none.
pub fn choose(listing: &str) -> Option<Simulator> {
    let listing: Value = serde_json::from_str(listing).ok()?;
    let runtimes = listing["devices"].as_object()?;
    let mut ios: Vec<(Vec<u32>, &Vec<Value>)> = runtimes
        .iter()
        .filter_map(|(runtime, devices)| Some((ios_version(runtime)?, devices.as_array()?)))
        .collect();
    ios.sort_by(|(a, _), (b, _)| b.cmp(a));
    ios.into_iter().find_map(|(version, devices)| {
        let iphones: Vec<&Value> = devices
            .iter()
            .filter(|device| device["isAvailable"].as_bool() != Some(false))
            .filter(|device| {
                device["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("iPhone"))
            })
            .collect();
        let booted = iphones
            .iter()
            .find(|device| device["state"].as_str() == Some("Booted"));
        let chosen = booted.or_else(|| iphones.first())?;
        Some(Simulator {
            udid: chosen["udid"].as_str()?.to_owned(),
            name: chosen["name"].as_str()?.to_owned(),
            os: version
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("."),
        })
    })
}

/// `[26, 5]` from `com.apple.CoreSimulator.SimRuntime.iOS-26-5`; none for another platform's.
fn ios_version(runtime: &str) -> Option<Vec<u32>> {
    let version = runtime.rsplit('.').next()?.strip_prefix("iOS-")?;
    version.split('-').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_booted_iphone_of_the_newest_ios_comes_first() {
        let listing = r#"{"devices": {
            "com.apple.CoreSimulator.SimRuntime.iOS-26-2": [
                {"name": "iPhone 16", "udid": "OLD", "state": "Booted", "isAvailable": true}],
            "com.apple.CoreSimulator.SimRuntime.iOS-26-5": [
                {"name": "iPad Air", "udid": "PAD", "state": "Booted", "isAvailable": true},
                {"name": "iPhone 17", "udid": "ONE", "state": "Shutdown", "isAvailable": true},
                {"name": "iPhone 17 Pro", "udid": "TWO", "state": "Booted", "isAvailable": true}],
            "com.apple.CoreSimulator.SimRuntime.watchOS-26-5": [
                {"name": "Apple Watch", "udid": "WATCH", "state": "Booted", "isAvailable": true}]
        }}"#;
        assert_eq!(
            choose(listing),
            Some(Simulator {
                udid: "TWO".to_owned(),
                name: "iPhone 17 Pro".to_owned(),
                os: "26.5".to_owned(),
            })
        );
        assert_eq!(choose(r#"{"devices": {}}"#), None);
    }
}
