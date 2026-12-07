- **A SwiftUI `body`'s mutants build, rather than being called unviable.** A `Bool` passed to a
  call, as `.animation(.default, value: item != nil)` or `.disabled(name == nil && !editing)`,
  had the whole statement around it as its switch, and in a `body` that is the whole view: each
  such mutant copied it, and a few copies left the compiler "unable to type-check this expression
  in reasonable time", which withdrew every mutant in the view as not compiling. Such an argument
  is now switched where it is, as a condition is.
