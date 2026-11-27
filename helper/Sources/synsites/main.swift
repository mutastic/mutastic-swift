// synsites <file.swift>: prints the file's sites as one line of JSON on stdout.

import Foundation
import SiteFinder

let arguments = CommandLine.arguments.dropFirst()
guard arguments.count == 1, let path = arguments.first else {
  FileHandle.standardError.write(Data("usage: synsites <file.swift>\n".utf8))
  exit(2)
}
guard let data = FileManager.default.contents(atPath: path) else {
  FileHandle.standardError.write(Data("synsites: can't read \(path)\n".utf8))
  exit(2)
}
// Bytes that aren't UTF-8 are replaced, never a crash: a file copied from a Mac can be anything.
// swiftlint:disable:next optional_data_string_conversion - replacing bad bytes is the point
let source = String(decoding: data, as: UTF8.self)
let encoder = JSONEncoder()
encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
let json = try encoder.encode(sites(in: source, file: path))
FileHandle.standardOutput.write(json + Data("\n".utf8))
