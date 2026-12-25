- **A failed `#expect` shows the value it got under Swift 6.4.** `(total(2, 3) → 5) == 6` had become
  `total(2, 3) == 6`, as Swift Testing now gives the value apart.
