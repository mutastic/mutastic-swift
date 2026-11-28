import Foundation
import SiteFinder
import Testing

/// Every fixture's sites are the ones its JSON holds, compared as values, so the JSON's layout
/// can differ between Foundations.
@Test(arguments: Fixtures.names)
func eachFixtureFindsItsGoldenSites(name: String) throws {
  let source = Fixtures.directory.appendingPathComponent(name)
  let found = try Fixtures.found(source, name: name)
  let golden = source.deletingPathExtension().appendingPathExtension("json")
  #expect(
    try Fixtures.golden(golden, for: found) == found, "\(name): run with SYNSITES_GOLDEN=write")
}

/// An empty list of fixtures would pass every case above by running none.
@Test func theFixturesAreThere() throws {
  let names = Fixtures.names
  #expect(names.count >= 20, "the fixtures in \(Fixtures.directory.path)")
  let everything = try FileManager.default.contentsOfDirectory(atPath: Fixtures.directory.path)
  for name in names {
    let json = name.replacingOccurrences(of: ".swift", with: ".json")
    #expect(everything.contains(json), "\(name) has no \(json)")
  }
}

/// The pricing sample, which every edition has: the sites it gets are the ones the other
/// editions' defaults make there, and more of the `stronger` operators.
@Test func thePricingSampleGetsItsSites() throws {
  let file = "samples/pricing/Sources/Pricing/Pricing.swift"
  let found = try Fixtures.found(Fixtures.repository.appendingPathComponent(file), name: file)
  let golden = Fixtures.directory.appendingPathComponent("pricing-sample.json")
  #expect(try Fixtures.golden(golden, for: found) == found)
  let defaults = found.sites.filter {
    [OperatorID.boundary, OperatorID.removeConditional, OperatorID.math, OperatorID.returnValue]
      .contains($0.operatorID)
  }
  #expect(
    defaults.map { "\($0.line):\($0.operatorID) \($0.original) -> \($0.replacement)" } == [
      "12:mutastic/remove-conditional total >= 100 -> false",
      "12:mutastic/remove-conditional total >= 100 -> true",
      "12:mutastic/boundary >= -> >",
      "13:mutastic/return-value total / 10 -> 0",
      "13:mutastic/math / -> *",
      "15:mutastic/return-value 0 -> 1",
      "20:mutastic/remove-conditional total < freeShippingFrom -> false",
      "20:mutastic/remove-conditional total < freeShippingFrom -> true",
      "20:mutastic/boundary < -> <=",
      "21:mutastic/return-value 5 -> 0",
      "23:mutastic/return-value 0 -> 1",
    ]
  )
}
