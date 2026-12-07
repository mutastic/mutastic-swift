enum Labels {
  static func short(_ text: String, to width: Int) -> String {
    text.count > width ? String(text.prefix(width)) + "…" : text
  }
}
