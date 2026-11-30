- **Each release has an archive for every machine the Swift edition runs on.** A tag builds
  `mutastic-swift-<version>-<target>.tar.gz` for Apple silicon and Intel Macs and for x86_64 and
  Arm64 Linux, with `SHA256SUMS` beside them, as mutastic-rs lays out its releases, so the front
  door can fetch the edition the first time it runs on a Swift project. Each archive is installed
  and run on a machine of its target before the release is published.
