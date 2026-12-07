// swift-tools-version:6.2
// A package as strict as Swift allows, every warning an error, so a warning in the code mutastic
// writes into its copy fails the run.

import PackageDescription

let strict: [SwiftSetting] = [
  .swiftLanguageMode(.v6),
  .strictMemorySafety(),
  .treatAllWarnings(as: .error),
]

let package = Package(
  name: "strict",
  targets: [
    .target(name: "Strict", swiftSettings: strict),
    .testTarget(name: "StrictTests", dependencies: ["Strict"], swiftSettings: strict),
  ]
)
