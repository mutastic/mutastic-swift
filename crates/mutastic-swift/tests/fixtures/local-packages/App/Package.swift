// swift-tools-version:6.0
import PackageDescription

let beside = ["Rates"].map { Package.Dependency.package(name: $0, path: "../\($0)") }
let package = Package(
  name: "App",
  dependencies: [.package(path: "../Shared"), .package(path: "Inside")] + beside,
  targets: [
    .target(name: "App", dependencies: ["Shared", "Inside", "Rates"]),
    .testTarget(name: "AppTests", dependencies: ["App"]),
  ]
)
