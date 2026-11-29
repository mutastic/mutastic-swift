- **Xcode projects and workspaces are read.** A `.xcworkspace` or `.xcodeproj`'s targets and test
  targets, what each tests, the Swift files each compiles (listed, or in Xcode 16's folders kept in
  step with the disk, but those their exceptions leave out), their platforms, deployment targets
  and Swift version, with the settings `.xcconfig` files give them; the shared schemes and the test
  plans they name; the packages each project uses; and the Xcode that last saved it, which names a
  failed build's cause when it's newer than the Mac's. Nothing runs them yet.
