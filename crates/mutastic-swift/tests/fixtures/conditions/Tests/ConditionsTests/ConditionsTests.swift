import New
import Old
import Testing

@Test func eachBranchTheBuildCompilesIsTheOneTested() {
  #expect(both(items: 2) == 10)
  #expect(feature(items: 2) == 4)
  #expect(day(items: 2) == 6)
  #expect(debug(items: 2) == 10)
}
