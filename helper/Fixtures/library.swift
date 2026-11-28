// library/swap-string, library/swap-math, library/swap-ends, library/swap-index-of and
// stream/swap-match: a library method becomes its counterpart.
import Foundation

func describe(_ names: [String], scores: [Int]) -> String {
  let loud = names.filter { $0.hasPrefix("A") }.map { $0.uppercased() }
  let best = scores.max() ?? 0
  let lowest = min(scores.first ?? 0, scores.last ?? 0)
  let start = names.firstIndex(of: "start")
  let anyHigh = scores.contains(where: { $0 > 90 })
  let allLow = scores.allSatisfy { $0 < 10 }
  let head = names.prefix(2)
  let rounded = floor(Double(best) / 3)
  return "\(loud) \(lowest) \(String(describing: start)) \(anyHigh) \(allLow) \(head) \(rounded)"
}
