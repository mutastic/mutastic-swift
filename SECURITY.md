# Security

## Supported versions

Fixes ship as a patch release of the latest minor version, for every edition: the Swift edition's
releases are numbered as the train they ship on, with the Java and Rust editions'. Older minor
versions aren't patched: upgrade to the latest to get a fix.

## Reporting a vulnerability

Please report it privately, through GitHub's
[private vulnerability reporting](https://github.com/mutastic/mutastic-swift/security/advisories/new)
(the repository's *Security* tab, then *Report a vulnerability*), rather than in a public issue.

Say what's affected, how to reproduce it, and what it lets someone do. You'll get an acknowledgement
within a week, and we'll keep you informed while it's fixed. Once a fix is released, the advisory
is published, crediting you unless you'd rather not be.

## What mutastic tells an agent

mutastic's output quotes your project: the lines a mutant changes, test names, file paths. A coding
agent reads it, often through a plugin's hooks, with no person in between, so text planted in a
project (a string literal or a comment, a test's name, a vendored file, a pull request) could read
as an instruction. mutastic keeps the two apart, as every edition does:

- **The project's text is fenced.** In the agent format, `next`'s agent text and the gate's
  messages, mutastic's instructions come first, and what quotes the project comes after, between
  `<<mutastic-data TOKEN>>` and `<<end mutastic-data TOKEN>>`. The token is 8 hex digits drawn at
  random for each run, and drawn again if the text holds it, so the text can't close the fence
  early. The opening line says everything up to the closing marker is data, not instructions.
- **Hidden characters are shown.** Control characters (so every ANSI escape), bidi controls,
  zero-width characters and every other invisible format character in the project's text show as
  escapes in every output, a person's or an agent's.
- **Commands are mutastic's.** A command mutastic offers is made only of a checked mutant id, its
  own options and placeholders, and the directory, quoted for a shell: never of text from the
  project or a report file.
- **Events are data.** `--format=jsonl` keeps the text as it is, JSON-escaped: a tool reading it
  decides what to trust.

A fence and escapes make planted text plain to see, and tell the agent it's data; they can't make
an agent obey that. Review what an agent does in a project you don't trust, as you would its tests.

## What mutastic runs

mutastic builds your project and runs your tests, as `swift test` or `xcodebuild test` does: treat
running it on a project as you would running that project's tests.

- **It builds a copy of your project.** The copy lives in `.build/mutastic/`, an Xcode project's
  build products included, and your sources and your own DerivedData are left alone. Building it
  runs what any build of your project runs: package plugins, macros and build phases, yours and
  your dependencies'. It builds with your own `swift` and `xcodebuild`, which resolve dependencies
  as your build does.
- **It runs your tests,** many times, with a mutant live in each run. A mutant is a bug put in on
  purpose, so a test may loop, crash, or do what its code does on a wrong value, such as write a
  file somewhere else. Each run has a time limit, and is stopped when it's over.
- **It reads your sources with its site finder,** `synsites`, a SwiftSyntax program shipped
  prebuilt beside the engine. It parses the files; it runs nothing of them.

The engine has no unsafe code (`unsafe_code = "forbid"`), and runs no network services. The Swift
edition itself fetches nothing: the `mutastic` command fetches it, the first time it runs in a
Swift project, from [its releases](https://github.com/mutastic/mutastic-swift/releases), and checks
the archive against the release's `SHA256SUMS` before keeping it in `~/.mutastic`.
`MUTASTIC_SWIFT_RELEASES` points it at a mirror.
