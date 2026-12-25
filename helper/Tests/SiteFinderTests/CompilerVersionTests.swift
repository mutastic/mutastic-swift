// The compiler version `#if compiler(>=…)` is decided by, as the engine reads it from
// `swift --version`: Swift 6.2's swiftc can't print its build configuration, and taking every
// toolchain for 6.3 put mutants in the branch a 6.2 build leaves out.

import SiteFinder
import SwiftIfConfig
import Testing

@Test(arguments: [
  ("6.2.4", VersionTuple(6, 2, 4)),
  ("6.2", VersionTuple(6, 2)),
  ("6.3-dev", VersionTuple(6, 3)),
  ("6.3.", VersionTuple(6, 3)),
  ("7", VersionTuple(7)),
])
func aCompilerVersionIsItsLeadingNumbers(named: String, version: VersionTuple) {
  #expect(Configuration.compilerVersion(named) == version)
}

@Test(arguments: ["", "dev", "-6.2", "٦.٢"])
func aCompilerVersionWithoutNumbersIsNone(named: String) {
  #expect(Configuration.compilerVersion(named) == nil)
}

@Test(arguments: [("6.2.4", 5), ("6.3.3", 2)])
func theBranchTheCompilerBuildsHasTheMutants(named: String, line: Int) throws {
  let source = """
    #if compiler(>=6.3)
      func surcharge(items: Int) -> Int { items + 3 }
    #else
      func surcharge(items: Int) -> Int {
        items + 3
      }
    #endif

    """
  var configuration = Configuration.host
  configuration.compiler.compilerVersion = try #require(Configuration.compilerVersion(named))
  let found = sites(in: Array(source.utf8), file: "Surcharge.swift", configuration: configuration)
  #expect(!found.sites.isEmpty)
  #expect(found.sites.allSatisfy { $0.line == line })
}

@Test(arguments: [
  ("4", VersionTuple(4, 1, 50)), ("4.2", VersionTuple(4, 2)), ("5", VersionTuple(5, 10)),
  ("6", VersionTuple(6, 2, 4)),
])
func aLanguageIsReadAsTheVersionTheCompilerTakesItFor(named: String, version: VersionTuple) {
  var configuration = Configuration.host
  configuration.compiler.compilerVersion = VersionTuple(6, 2, 4)
  configuration.readAs(language: named)
  #expect(configuration.languageVersion == version)
}
