// swift-tools-version:6.1
import PackageDescription

let package = Package(
  name: "conditions",
  traits: [.default(enabledTraits: ["Weekend"]), "Weekend", "Holiday"],
  targets: [
    .target(
      name: "Old",
      swiftSettings: [
        .swiftLanguageMode(.v5), .define("FAST", .when(configuration: .release)),
      ]),
    .target(name: "New", dependencies: ["Old"], swiftSettings: [.define("FEATURE")]),
    .testTarget(name: "ConditionsTests", dependencies: ["New", "Old"]),
  ]
)
