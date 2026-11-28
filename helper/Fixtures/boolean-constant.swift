// mutastic/boolean-constant: a `true` or `false` passed to a call is turned over.
func render(_ text: String, bold: Bool) -> String {
  bold ? "**\(text)**" : text
}

func title() -> String {
  render("Total", bold: true)
}
