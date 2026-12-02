- **Release archives are named by os and architecture.** `mutastic-swift-1.5.0-macos-arm64.tar.gz`,
  `-macos-x86_64`, `-linux-arm64` and `-linux-x86_64`, as mutastic-rs names its own, where they were
  to be named by Rust's target; the front door's first-use fetch asks for these names.
