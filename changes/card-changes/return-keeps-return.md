- **A changed return value's card shows the statement the mutant runs.** A returned value's card
  showed `+ 0` under `- return total / 10`, as if the mutant were the bare value, and an
  other-arithmetic mutant's showed its operator's whole expression in place of the operator,
  `+ return total total % 10 10`. Each now shows the code the mutant puts in, `+ return 0` and
  `+ return total % 10`. The report's location and replacement, and the event's `original`, are
  the changed value's too, as the caret already was.
