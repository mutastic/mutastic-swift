# Mutant ids

Every mutant has an id, `m` and eight hex digits, such as `m86f9a31d`. It's how you name a mutant to
mutastic: `mutastic verify m86f9a31d samples/pricing` checks that one, `mutastic run
--only=m86f9a31d samples/pricing` runs only it, and `mutastic explain m86f9a31d samples/pricing`
shows what it is. Scripts, CI jobs, ignores and coding agents keep ids, so an id has to keep naming
the same mutant while you work.

## What an id is made of

An id is the start of a SHA-256 over what the mutant is:

- the file's path in the package, such as `Sources/Pricing/Pricing.swift`;
- the declaration it's in, with its type and its argument labels, such as
  `Pricing.discount(total:)`;
- the operator, such as `mutastic/boundary`;
- the code it changes, and what it changes it to, with each run of whitespace and comments
  squeezed to one space;
- and, when the same change can be made more than once in that declaration, which one it is,
  counted from the top.

There's no line number in it, so code moving around a mutant doesn't change it. The `fingerprint`
in `--format=jsonl` is the same hash, longer. The Swift edition hashes its own name in first, so a
Swift id never names a Java or Rust mutant.

## What keeps an id

- **Code moving within its file.** Lines added or removed above it, or the declaration moved
  within its file.
- **Line breaks and comments.** A long condition broken over two lines, a comment added inside
  it, or more spaces where there were some: each run of them counts as one space. Spaces added
  where there were none (`a<b` to `a < b`) are a change, and so is any change inside a string.
- **Other changes in the declaration,** unless they add or remove the same change earlier in it.
- **Other operators.** An id doesn't depend on which operators a run uses, or which mutants it
  shows: an id shown by an `--operators=all` run works with `verify` on its own, without naming
  the set again.

## What changes an id

- **The change itself.** Edit the code at the site (`total >= 100` to `total >= 120`), and its
  mutants are new ones, with new ids.
- **The file.** Renaming the file, or moving the declaration to another file, such as an
  `extension` of its type in a file of its own, gives every mutant in it a new id. The file tells
  apart two `private` functions of one name in different files of a package. A baseline and the
  ignores hold mutants by their ids, so after a rename a miss the baseline had reads as new, and an
  ignore no longer holds: take the baseline again, and ignore the mutant again by its new id.
- **The declaration.** Renaming it or its type, or changing an argument label.
- **The same change made earlier in the declaration.** A second `total >= 100` added above the
  first takes the first one's place in the count: the new one gets the old one's ids, and the old
  one gets new ones. Deleting one moves the ones below it up the count in the same way.

When an id you kept names no mutant of the package, mutastic says so. An id one digit, or one swap,
from a mutant's is offered as that mutant's, with the command corrected:

<!-- output: errors/unknown-id -->
```text
mutastic: m86f9a31e isn't a mutant of pricing. There's one called m86f9a31d.
  mutastic verify m86f9a31d samples/pricing
```

## Twins keep their ids

Two mutants at one place may always do the same, as a returned `total > 0` made `true` by
`mutastic/remove-conditional` and by `mutastic/return-value` does. Both keep their ids. Only one
runs, and the other says it's the same as that one. Either id works with `verify`, `explain`,
`ignore` and `run --only`, so an id you kept from before still names its mutant.
