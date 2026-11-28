// The fixtures: a Swift file per operator and per skip in helper/Fixtures, each beside the JSON the
// finder must print for it. To write the JSON again after a change meant to move it, run the tests
// with SYNSITES_GOLDEN=write, and read the diff before committing it.

import Foundation
import SiteFinder
import SwiftIfConfig

enum Fixtures {
  /// helper/Fixtures, found from this file, so the tests read it wherever they're run from.
  static let directory = URL(fileURLWithPath: #filePath)
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("Fixtures")

  /// The repository's root, for the samples.
  static let repository = directory.deletingLastPathComponent().deletingLastPathComponent()

  /// Each fixture's name, `boundary.swift`.
  static var names: [String] {
    let listed = (try? FileManager.default.contentsOfDirectory(atPath: directory.path)) ?? []
    return listed.filter { $0.hasSuffix(".swift") }.sorted()
  }

  /// The configuration the fixtures are found with, the same on every machine: Linux, x86_64,
  /// Swift 6.3, with `DEBUG` set and Foundation and Glibc importable.
  static var configuration: Configuration {
    var compiler = StaticBuildConfiguration(
      customConditions: ["DEBUG"],
      targetOSs: ["Linux"],
      targetArchitectures: ["x86_64"],
      targetRuntimes: ["_Native", "_multithreaded"],
      targetObjectFileFormats: ["ELF"],
      languageVersion: VersionTuple(6),
      compilerVersion: VersionTuple(6, 3)
    )
    compiler.targetAtomicBitWidths = [8, 16, 32, 64]
    return Configuration(compiler: compiler, importable: ["Swift", "Foundation", "Glibc"])
  }

  /// The sites the finder makes in `url`, named `name`.
  static func found(_ url: URL, name: String) throws -> FileSites {
    let bytes = try [UInt8](Data(contentsOf: url))
    return sites(in: bytes, file: name, configuration: configuration)
  }

  static func encoded(_ found: FileSites) throws -> Data {
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes]
    return try encoder.encode(found) + Data("\n".utf8)
  }

  /// Whether this run writes the golden JSON rather than checking it.
  static var writing: Bool {
    ProcessInfo.processInfo.environment["SYNSITES_GOLDEN"] == "write"
  }

  /// The JSON `golden` holds, or `found` written to it when the run writes them.
  static func golden(_ golden: URL, for found: FileSites) throws -> FileSites {
    if writing {
      try encoded(found).write(to: golden)
      return found
    }
    return try JSONDecoder().decode(FileSites.self, from: Data(contentsOf: golden))
  }
}
