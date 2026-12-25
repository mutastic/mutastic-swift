// Two functions of one name and labels that differ only in a type: each has its own signature, so
// each one's inputs are recorded in its own body.

func share(of bill: Int, tip: Int = 0) -> Int {
  bill / 2
}

func share(of bill: [Int], tip: Int = 0) -> Int {
  bill.count - tip
}

// A function inside a getter: its signature isn't the getter's, which has none.
struct Till {
  var fee: Int {
    func half(n: Int) -> Int { n / 2 }
    return half(n: 10) + 1
  }
}
