// swift-tools-version:6.0
// The SwiftSyntax site finder the Rust engine calls: it parses a Swift file and prints what it
// finds as JSON. Shipped prebuilt per platform, since SwiftSyntax takes minutes to build.

import PackageDescription

let package = Package(
  name: "synsites",
  platforms: [.macOS(.v13)],
  products: [
    .executable(name: "synsites", targets: ["synsites"])
  ],
  dependencies: [
    .package(url: "https://github.com/swiftlang/swift-syntax.git", from: "603.0.0")
  ],
  targets: [
    .target(
      name: "SiteFinder",
      dependencies: [
        .product(name: "SwiftParser", package: "swift-syntax"),
        .product(name: "SwiftIfConfig", package: "swift-syntax"),
        .product(name: "SwiftOperators", package: "swift-syntax"),
        .product(name: "SwiftSyntax", package: "swift-syntax"),
      ]
    ),
    .executableTarget(name: "synsites", dependencies: ["SiteFinder"]),
    .testTarget(name: "SiteFinderTests", dependencies: ["SiteFinder"]),
  ]
)
