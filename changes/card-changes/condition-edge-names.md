- **A suggested test for a condition made always true is named for its edge.** For `if total >= 30`,
  the test of an order below it is `loyaltyCreditJustBelowTheTotalEdge`, not
  `loyaltyCreditWithTotal29`, as the other editions name it: the mutant's operands are its
  comparison's sides, `total` and `30`, where they were empty.
