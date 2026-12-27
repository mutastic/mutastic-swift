- **A property test's saved failure no longer carries over from one mutant to the next.** proptastic
  saves the input a test failed on and tries it first the next time, so what one mutant broke
  could make a test fail with no mutant in, and its catches stopped counting. mutastic now gives
  every test process proptastic's settings, as its Rust and Java editions do: nothing saved or
  replayed, each test's own tries, and one seed for every run, `0x0` unless you set
  `PROPTASTIC_SEED`. So a mutant only some inputs catch gets the same result each time.
