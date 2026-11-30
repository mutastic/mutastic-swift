- **A missed mutant's card writes the test to add.** As the Java and Rust editions do, the run calls
  the function on candidate inputs, the constants near the change and the values the tests passed,
  as the code is and with the mutant in, and writes a Swift Testing test of the first input they
  differ on, with what the code gives today: `#expect(Pricing().discount(total: 100) == 10)`. It's
  in the card, the agent format's `test to add`, and `suggestedTest` and `suggestion` in the events
  and mutation.json. A SwiftPM package's functions a test can call with whole numbers get one; an
  Xcode project's don't yet.
