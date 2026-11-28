// stream/remove-stage: a stage left out of a chain that goes on, or of the sequence a loop walks.
// Not `sorted` or `reversed` before something that doesn't notice order, and not a chain's end.
func report(_ scores: [Int]) -> Int {
  let paid = scores.filter { $0 > 0 }.map { $0 * 2 }
  var total = paid.sorted().first ?? 0
  for score in scores.reversed() {
    total += score
  }
  total += scores.sorted().count
  let last = scores.dropFirst()
  return total + last.count
}
