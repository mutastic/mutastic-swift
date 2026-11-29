- **`mutastic.yaml`, ignores, `--only` and `verify`.** A run reads `mutastic.yaml` as every edition
  does, and runs its `operators:`, or `--operators`, or the defaults, the Rust edition's where
  Swift has the shape (`stronger`, `extended` and `all` add the rest). A mutant in
  `.mutastic/ignores.yaml` is skipped with its reason. `--only` runs some mutants by id, and
  `verify` says of each whether a test catches it now, passing when every one is. Every other
  command a card offers names itself as still being built.
