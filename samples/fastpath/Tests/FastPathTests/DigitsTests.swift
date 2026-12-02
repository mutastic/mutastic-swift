import FastPath
import Testing

@Test func readsAFewDigits() {
  #expect(read("7") == 7)
  #expect(read("123") == 123)
}

@Test func readsNineDigits() {
  #expect(read("123456789") == 123_456_789)
}

@Test func readsMoreThanAnInt32Holds() {
  #expect(read("12345678901") == 12_345_678_901)
}

@Test func refusesMoreThanAnIntHolds() {
  #expect(read("12345678901234567890") == nil)
}
