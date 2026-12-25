// synsites [--compiler-version VERSION] [--sdk DIR] [TARGET OPTIONS] FILE...
//          [--target [TARGET OPTIONS] FILE...]...
// synsites --declarations FILE...
//
// Prints each file's sites as one line of JSON on stdout, in the order the files are given (JSON
// Lines; ARCHITECTURE.md has the schema). A file that can't be read is a line that says so: one bad
// file never stops the rest.
//
// The options say what decides a file's `#if`s, for the files after them. --target starts another
// target's, from those given before the first, which are every target's: --compiler-version, and
// --sdk, the SDK whose modules `#if canImport(…)` finds. A target's are --build-config, its
// configuration as `swiftc -frontend -parse -print-static-build-config` prints it; or, for a
// compiler that can't print one, --language-version (`5`), --simulator (`iOS`), --define and
// --feature, one for each. --can-import names a module it finds besides the platform's own.
// Without any, it's the machine it runs on, built by the compiler --compiler-version names
// (`6.2.4`, as `swift --version` says it).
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
  "usage: synsites [--compiler-version VERSION] [--sdk DIR] [--build-config FILE]"
  + " [--language-version VERSION] [--simulator SYSTEM] [--define NAME]... [--feature NAME]..."
  + " [--can-import MODULE]... FILE... [--target ...]...\n"
  + "       synsites --declarations FILE..."
/// What the files after the options so far are read as.
var configuration = Configuration.host
/// What each target starts from: the options before the first `--target`.
var everyTarget: Configuration?
var files: [(file: String, configuration: Configuration)] = []
var arguments = CommandLine.arguments.dropFirst()[...]
var configured = false
var declaring = false

/// The word after `option`, which needs one.
@MainActor func value(of option: String, _ what: String) -> String {
  guard let value = arguments.popFirst() else { fail("\(option) needs \(what)\n\(usage)") }
  return value
}

while let argument = arguments.popFirst() {
  switch argument {
  case "--target":
    configuration = everyTarget ?? configuration
    everyTarget = configuration
    configured = false
  case "--build-config":
    let path = value(of: argument, "a file")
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
    let named = value(of: argument, "a version")
    // A configuration swiftc printed has its own; one that can't be read leaves the host's.
    if !configured, let version = Configuration.compilerVersion(named) {
      configuration.compiler.compilerVersion = version
      configuration.readAs(language: "6")
    }
  case "--language-version":
    configuration.readAs(language: value(of: argument, "a version"))
  case "--simulator":
    configuration.readFor(simulatorOf: value(of: argument, "a system"))
  case "--sdk":
    configuration.importFrom(sdk: value(of: argument, "a directory"))
  case "--define":
    configuration.compiler.customConditions.insert(value(of: argument, "a name"))
  case "--feature":
    configuration.compiler.features.insert(value(of: argument, "a name"))
  case "--can-import":
    configuration.importable.insert(value(of: argument, "a module"))
  case "--declarations":
    declaring = true
  case "--help", "-h":
    print(usage)
    exit(0)
  default:
    if argument.hasPrefix("--") { fail("\(argument) isn't an option\n\(usage)") }
    files.append((argument, configuration))
  }
}
guard !files.isEmpty else { fail("no files given\n\(usage)") }

let encoder = JSONEncoder()
encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
if declaring {
  for (file, _) in files {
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
let contents = files.map { FileManager.default.contents(atPath: $0.file).map { [UInt8]($0) } }
let output = outputFunctions(in: zip(files, contents).map { (file: $0.file, bytes: $1) })
for ((file, configuration), bytes) in zip(files, contents) {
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
