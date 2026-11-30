- **A function whose one `switch` or `if` returns from each branch builds with its recorder.** Its
  body was taken for one expression, so the recorder wrote `return` before it, and Swift refused
  the build: a `return` can't leave a `switch` expression. The run stopped. Such a body is now
  read as statements, and the recorder goes first in it. A `throw` in a branch still leaves it an
  expression.
