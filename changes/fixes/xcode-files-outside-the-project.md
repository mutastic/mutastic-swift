- **An Xcode project that uses a package or files outside its own directory builds.** One in `App`
  with a local package at `../Shared` stopped with "the package at … cannot be accessed", as
  mutastic's copy of `App` is in another directory. The copy's project now names what it uses
  outside by where it is, files, packages, settings such as `INFOPLIST_FILE`, and a workspace's
  other projects among them. That code is built as it is, with no mutants in it.
