// swift-tools-version: 6.0
import PackageDescription

let package = Package(
  name: "Outcomes",
  targets: [
    .target(name: "Outcomes"),
    .testTarget(name: "OutcomesTests", dependencies: ["Outcomes"]),
  ]
)
