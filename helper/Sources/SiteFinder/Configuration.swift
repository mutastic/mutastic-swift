// Which `#if` branches the build compiles: a branch it doesn't gets no mutants, since a mutant
// there could never run. The engine gives the target's configuration, as the compiler prints it
// (`swiftc -frontend -parse -print-static-build-config`), and the modules the target can import;
// without them the finder assumes the machine it runs on, and the compiler version the engine
// read from `swift --version`, since `-print-static-build-config` is Swift 6.3's.

import SwiftIfConfig
import SwiftSyntax

/// What `#if` is decided by: the compiler's static configuration, and the modules `canImport`
/// finds.
public struct Configuration: BuildConfiguration {
  public var compiler: StaticBuildConfiguration
  /// The modules `canImport(M)` is true for. Any other is false: a guess either way, and false
  /// keeps a mutant out of code that might not be built.
  public var importable: Set<String>

  public init(compiler: StaticBuildConfiguration, importable: Set<String>) {
    self.compiler = compiler
    self.importable = importable
  }

  /// The machine the finder runs on, with the Swift 6.3 toolchain's modules for its platform.
  public static var host: Configuration {
    var compiler = StaticBuildConfiguration(
      languageVersion: VersionTuple(6),
      compilerVersion: VersionTuple(6, 3)
    )
    compiler.targetPointerBitWidth = 64
    compiler.targetAtomicBitWidths = [8, 16, 32, 64]
    compiler.endianness = .little
    #if os(macOS)
      compiler.targetOSs = ["macOS", "OSX"]
      compiler.targetRuntimes = ["_ObjC", "_multithreaded"]
      compiler.targetObjectFileFormats = ["MachO"]
      let modules = darwinModules
    #else
      compiler.targetOSs = ["Linux"]
      compiler.targetRuntimes = ["_Native", "_multithreaded"]
      compiler.targetObjectFileFormats = ["ELF"]
      let modules = linuxModules
    #endif
    #if arch(arm64)
      compiler.targetArchitectures = ["arm64"]
    #else
      compiler.targetArchitectures = ["x86_64"]
    #endif
    return Configuration(compiler: compiler, importable: modules)
  }

  /// The numbers a compiler version starts with, as `swift --version` names it: `6.2.4`, or `6.3`
  /// of a snapshot's `6.3-dev`; `nil` if it has none.
  public static func compilerVersion(_ named: String) -> VersionTuple? {
    var numbers = named.prefix { $0.isASCII && ($0.isNumber || $0 == ".") }
    while numbers.hasSuffix(".") { numbers = numbers.dropLast() }
    return VersionTuple(parsing: String(numbers))
  }

  static let darwinModules: Set<String> = [
    "Swift", "Darwin", "Foundation", "Dispatch", "ObjectiveC", "CoreFoundation", "os", "OSLog",
    "Combine", "Security", "Network", "CryptoKit", "AppKit", "SwiftUI", "XCTest", "Testing",
    "_Concurrency", "Synchronization",
  ]
  static let linuxModules: Set<String> = [
    "Swift", "Glibc", "Foundation", "FoundationEssentials", "FoundationInternationalization",
    "FoundationNetworking", "FoundationXML", "Dispatch", "XCTest", "Testing", "_Concurrency",
    "Synchronization",
  ]

  // BuildConfiguration: the compiler's answers, and `canImport` from `importable`.

  public func isCustomConditionSet(name: String) throws -> Bool {
    compiler.isCustomConditionSet(name: name)
  }
  public func hasFeature(name: String) throws -> Bool { compiler.hasFeature(name: name) }
  public func hasAttribute(name: String) throws -> Bool { compiler.hasAttribute(name: name) }
  public func canImport(
    importPath: [(TokenSyntax, String)],
    version: CanImportVersion
  ) throws -> Bool {
    importable.contains(importPath.map(\.1).joined(separator: "."))
  }
  public func isActiveTargetOS(name: String) throws -> Bool {
    compiler.isActiveTargetOS(name: name)
  }
  public func isActiveTargetArchitecture(name: String) throws -> Bool {
    compiler.isActiveTargetArchitecture(name: name)
  }
  public func isActiveTargetEnvironment(name: String) throws -> Bool {
    compiler.isActiveTargetEnvironment(name: name)
  }
  public func isActiveTargetRuntime(name: String) throws -> Bool {
    compiler.isActiveTargetRuntime(name: name)
  }
  public func isActiveTargetPointerAuthentication(name: String) throws -> Bool {
    compiler.isActiveTargetPointerAuthentication(name: name)
  }
  public func isActiveTargetObjectFormat(name: String) throws -> Bool {
    compiler.isActiveTargetObjectFormat(name: name)
  }
  public var targetPointerBitWidth: Int { compiler.targetPointerBitWidth }
  public var targetAtomicBitWidths: [Int] { compiler.targetAtomicBitWidths }
  public var endianness: Endianness { compiler.endianness }
  public var languageVersion: VersionTuple { compiler.languageVersion }
  public var compilerVersion: VersionTuple { compiler.compilerVersion }
}
