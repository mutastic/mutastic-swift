- **The run goes through mutastic-core's parts.** The edition depends on mutastic-rs's
  `mutastic-core` at a commit, and `run::parts` implements its `ProjectReader`, `SiteFinder`,
  `Build` and `TestRunner` for SwiftPM by wrapping the package reader, the site finder, the writer
  and settle, and the launcher. What a run finds is the core's model, and each mutant has the
  core's id. Tests are listed before they run: Swift Testing's from the event stream a listing
  writes, XCTest's from the JSON its tests are dumped as. What a run prints is unchanged.
