- **Installed whole, with nothing to set.** `just install` builds the Swift edition for release and
  puts the site finder, `synsites`, beside `mutastic-swift` in `~/.mutastic/swift-<version>/`,
  where mutastic looks for it; a release's archive holds the two side by side the same way. Run
  from there, or through a link to it, mutastic-swift finds `synsites` with no
  `MUTASTIC_SWIFT_SYNSITES`.
