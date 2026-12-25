- **An iOS app's `#if os(iOS)` code has mutants.** An Xcode project was read as one for the Mac with
  nothing set, so code under `#if os(iOS)`, `#if canImport(UIKit)` or `#if DEBUG` got none, and
  nothing said so. Each target is now read by its Debug settings, for the platform its tests run on.
  - **`#if canImport(…)` finds every framework the SDK has.** On a Mac mutastic went by a short list of
  its own, without StoreKit or WebKit, say.
