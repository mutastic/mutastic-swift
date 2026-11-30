/// Whether any invoice is overdue.
public func anyOverdue(_ days: [Int]) -> Bool {
  days.contains(where: { $0 > 30 })
}

/// The total of the invoices that are paid.
public func paidTotal(_ amounts: [Int]) -> Int {
  amounts.filter { $0 > 0 }.reduce(0, +)
}
