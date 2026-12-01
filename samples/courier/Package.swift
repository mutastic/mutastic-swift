// swift-tools-version:6.0
// A courier's round, for the docs' output section: a run long enough to show what mutastic says
// while it works. The one test takes a second and a half, as a slow integration test does, and a
// mutant that makes the courier wait at a door takes six seconds more, well past what its test
// took, though inside its time limit. With one worker each mutant takes its turn, so the run shows
// the same steps every time.

import PackageDescription

let package = Package(
  name: "courier",
  targets: [
    .target(name: "Courier"),
    .testTarget(name: "CourierTests", dependencies: ["Courier"]),
  ]
)
