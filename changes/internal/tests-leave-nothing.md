- **The tests leave nothing behind.** A test's copy of a package is in a `Scratch` directory, which
  is removed when the test ends, a failing one too, and the build every test of the binary shares
  is in Cargo's own `target/tmp`; each copy took 65 MB, and hundreds of them filled two machines'
  disks. A test checks that a run leaves nothing in its temporary directory.
