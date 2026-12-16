// synsites [--build-config FILE] [--compiler-version VERSION] [--can-import MODULE]... FILE...
// synsites --declarations FILE...
//
// Prints each file's sites as one line of JSON on stdout, in the order the files are given (JSON
// Lines; ARCHITECTURE.md has the schema). --build-config is the target's configuration as
// `swiftc -frontend -parse -print-static-build-config` prints it; each --can-import names a module
// `#if canImport(…)` finds. Without them, the machine it runs on, built by the compiler
// --compiler-version names (`6.2.4`, as `swift --version` says it). A file that can't be read is a
// line that says so: one bad file never stops the rest.
//
// With --declarations, it prints each file's function declarations instead, one line of JSON per
// file: each function's name as a site's scope names it, and the line and column of its name.
// The report finds a test's declaration by it.

import Foundation
import SiteFinder
import SwiftIfConfig

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data("synsites: \(message)\n".utf8))
  exit(2)
}

let usage =
  "usage: synsites [--build-config FILE] [--compiler-version VERSION] [--can-import MODULE]..."
  + " FILE...\n"
  + "       synsites --declarations FILE..."
var configuration = Configuration.host
var files: [String] = []
var arguments = CommandLine.arguments.dropFirst()[...]
var configured = false
var imports: Set<String> = []
var declaring = false
while let argument = arguments.popFirst() {
  switch argument {
  case "--build-config":
    guard let path = arguments.popFirst() else { fail("--build-config needs a file\n\(usage)") }
    guard let data = FileManager.default.contents(atPath: path) else {
      fail("can't read the build configuration \(path)")
    }
    do {
      configuration.compiler = try JSONDecoder().decode(StaticBuildConfiguration.self, from: data)
      configured = true
    } catch {
      fail("\(path) isn't a build configuration swiftc printed: \(error)")
    }
  case "--compiler-version":
    guard let named = arguments.popFirst() else {
      fail("--compiler-version needs a version\n\(usage)")
    }
    // A configuration swiftc printed has its own; one that can't be read leaves the host's.
    if !configured, let version = Configuration.compilerVersion(named) {
      configuration.compiler.compilerVersion = version
    }
  case "--can-import":
    guard let module = arguments.popFirst() else { fail("--can-import needs a module\n\(usage)") }
    imports.insert(module)
  case "--declarations":
    declaring = true
  case "--help", "-h":
    print(usage)
    exit(0)
  default:
    if argument.hasPrefix("--") { fail("\(argument) isn't an option\n\(usage)") }
    files.append(argument)
  }
}
guard !files.isEmpty else { fail("no files given\n\(usage)") }
// A configuration given is the target's, with only the modules named for it.
if configured || !imports.isEmpty { configuration.importable = imports }

let encoder = JSONEncoder()
encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
if declaring {
  for file in files {
    let found =
      FileManager.default.contents(atPath: file).map {
        declarations(in: [UInt8]($0), file: file)
      } ?? FileDeclarations.unreadable(file)
    do {
      FileHandle.standardOutput.write(try encoder.encode(found) + Data("\n".utf8))
    } catch {
      fail("can't write \(file)'s declarations as JSON: \(error)")
    }
  }
  exit(0)
}
// Every file is read first, for the project's functions that only write output, whose calls in any
// file are arid.
let contents = files.map { FileManager.default.contents(atPath: $0).map { [UInt8]($0) } }
let output = outputFunctions(in: Array(zip(files, contents)).map { (file: $0, bytes: $1) })
for (file, bytes) in zip(files, contents) {
  let found: FileSites
  if let bytes {
    found = sites(in: bytes, file: file, configuration: configuration, output: output)
  } else {
    found = FileSites.unreadable(file)
  }
  do {
    FileHandle.standardOutput.write(try encoder.encode(found) + Data("\n".utf8))
  } catch {
    fail("can't write \(file)'s sites as JSON: \(error)")
  }
}
