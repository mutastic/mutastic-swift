- **A file mutastic writes straight after a build is built again.** The Swift compiler takes a
  source written in the same second its last build ended in for one it has already compiled, and
  keeps the old object. A build written straight after another, as the next settle round or a
  `gate check` after `verify` writes it, could leave out its mutants: no test reached any of them,
  and the gate said code its tests reach had no test. mutastic now waits out the second a build
  ends in before it writes the next.
