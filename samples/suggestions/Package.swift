// swift-tools-version:6.0
// The suggestions sample: a function a test reaches but doesn't check at its edge, and functions
// no test reaches, for the suggested tests a run writes and the assertions it starts them with.

import PackageDescription

let package = Package(
  name: "suggestions",
  targets: [
    .target(name: "Suggestions"),
    .testTarget(name: "SuggestionsTests", dependencies: ["Suggestions"]),
  ]
)
