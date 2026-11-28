- **The copy mutants are built in keeps every target.** `project::copy` copies the whole package:
  its C, C++ and Objective-C targets, headers, module maps and resources, which its Swift targets
  build on (swift-nio's `NIOCore` over its C target `CNIOAtomics`). The spike copied the Swift
  sources alone, so such a package didn't build. Build output, `.git` and AppleDouble `._*` files
  are left out, links stay links, and a file whose bytes haven't changed isn't written again.
