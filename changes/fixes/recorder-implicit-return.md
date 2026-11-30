- **A function whose body is one expression builds when its inputs are recorded.** `{ total / 10 }`
  returns its expression without a `return`; the recorder of its inputs, written before it, left
  the body a statement and an expression, and the build failed with "missing return". The recorder
  now goes before the expression, and returns it.
