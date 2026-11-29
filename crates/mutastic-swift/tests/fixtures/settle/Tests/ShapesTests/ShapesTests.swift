import Shapes
import Testing

@Test func ratios() { #expect(ratio(6, 3) == 2) }

@Test func holdsWhatItHas() { #expect(holds([1, 2], 2)) }

@Test func countsThePositive() { #expect(count([1, -1, 2]) == 3) }
