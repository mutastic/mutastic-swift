// Arid: a number that only sizes a collection's first allocation, and the arithmetic that works it
// out, are made and marked. Removing the call that reserves stays counted, as does a number that
// sizes the contents, a count or a bound.
import Foundation

struct Palette {
  func colors(size: Int) -> [Int] {
    var colors: [Int] = []
    colors.reserveCapacity(size * size)
    var names = Dictionary<String, Int>(minimumCapacity: (size + 1) * 2)
    names["first"] = 1
    let buffer = Data(capacity: size - 1)
    var seen = Set<Int>(minimumCapacity: 16)
    seen.insert(buffer.count)
    for index in 0..<size * size {
      colors.append(index % 7)
    }
    return colors + Array(repeating: 0, count: size + 1)
  }
}
