// swift-tools-version:6.0
// Values outside a body, which Swift works out when they're read: a stored property's, a global's
// and a default argument. Its tests catch every mutant there, so a run that scores it whole has
// built each one and switched it at run time.

import PackageDescription

let package = Package(
  name: "values",
  targets: [
    .target(name: "Values"),
    .testTarget(name: "ValuesTests", dependencies: ["Values"]),
  ]
)
