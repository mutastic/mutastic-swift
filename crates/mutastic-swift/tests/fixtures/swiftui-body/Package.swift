// swift-tools-version: 6.0
import PackageDescription

let package = Package(
  name: "Panel",
  platforms: [.macOS(.v15)],
  targets: [
    .target(name: "Panel"),
    .testTarget(name: "PanelTests", dependencies: ["Panel"]),
  ]
)
