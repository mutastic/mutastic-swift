- **Overloads that differ only in a type are told apart.** With `share(of: Int)` beside
  `share(of: [Int])`, the second was taken for the first. A run could stop on `an error no mutant is
  near`, and a suggested test could call the wrong one.
