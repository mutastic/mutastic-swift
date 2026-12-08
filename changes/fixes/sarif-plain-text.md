- **SARIF rules and `explain` say what the operator does, and SARIF reads as plain text.** A rule's
  descriptions were "A mutant of mutastic/boundary that no test catches.", and `explain`'s operator
  line said only the change; both now say what the operator changes, from its section in the docs,
  as the other editions do. Jenkins' Warnings NG showed a result's message with its Markdown
  backticks, and GitHub showed the descriptions' too: each `text` is now plain, and a message has
  no `markdown`, which Warnings NG took before its text. A rule's help was its description again;
  it is now the link to how to write the test that catches it (#176, #177, #179).
