// swift-tools-version: 6.0
import PackageDescription

let package = Package(
  name: "left-files",
  targets: [
    .target(name: "Outbox"),
    .testTarget(name: "OutboxTests", dependencies: ["Outbox"]),
  ]
)
