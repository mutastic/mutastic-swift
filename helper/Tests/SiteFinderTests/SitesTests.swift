import Foundation
import SiteFinder
import Testing

@Test func eachOperatorIsFoundWithItsPlace() {
  let found = sites(in: "let big = total >= 100 && !free\n", file: "Pricing.swift")
  #expect(found.file == "Pricing.swift")
  #expect(
    found.sites == [
      Site(text: "&&", line: 1, column: 24),
      Site(text: ">=", line: 1, column: 17),
    ]
  )
}

// Folding is why the helper is SwiftSyntax: `&&` binds looser than `==`, so the tree's root is
// `&&`, and each `==` is one of its sides. Unfolded, the parse is a flat sequence with no
// operator's sides known at all, and a parser that ignored precedence would nest them wrongly.
@Test func precedenceShapesTheTree() {
  let found = sites(in: "a == b && c == d", file: "f.swift")
  #expect(found.sites.map(\.text) == ["&&", "==", "=="])
}

@Test func theJSONIsOneObjectWithSortedKeys() throws {
  let encoder = JSONEncoder()
  encoder.outputFormatting = [.sortedKeys]
  let json = try encoder.encode(sites(in: "x + 1", file: "f.swift"))
  #expect(
    String(bytes: json, encoding: .utf8)
      == #"{"file":"f.swift","sites":[{"column":3,"line":1,"text":"+"}]}"#
  )
}
