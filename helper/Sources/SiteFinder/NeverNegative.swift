// A comparison of an unsigned value with 0: `n == 0` where `n` is a `UInt`. The value can't be
// below 0, so a mutant of the comparison that differs from it only below 0 is equivalent, and is
// skipped, as the Java and Rust editions skip it: `n == 0` made `n <= 0`, `n > 0` made `n != 0`,
// `n >= 0` made always true.
//
// The rule acts only on what the source proves. A value is unsigned when it's a name or a stored
// property whose type is written `UInt` or `UInt8` to `UInt64` (a parameter, a binding with its
// type written, a stored property of the type the code is in, or of a binding of a type this file
// declares); a value made one, `UInt(x)`; or arithmetic on those, which can't go below 0 either:
// a subtraction that would traps first. A type that's inferred or generic, and a collection's
// `count`, which a type of the project's own can give as it likes, and the mutants run.

import SwiftSyntax

enum NeverNegative {
  /// The unsigned types, as a declaration writes them.
  static let unsigned: Set<String> = [
    "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "Swift.UInt",
  ]

  /// Why `candidate`'s change of a comparison with 0 is equivalent, or `nil` when the source
  /// doesn't prove the value unsigned or the change differs above 0 too.
  static func reason(for candidate: Candidate, in declaration: Syntax) -> String? {
    guard let compared = candidate.node.as(InfixOperatorExprSyntax.self),
      let before = Guarded.operatorText(compared), Truth.ordered.contains(before),
      let after = Truth.of(candidate.replacement)
    else { return nil }
    let left = Guarded.unparenthesized(compared.leftOperand)
    let right = Guarded.unparenthesized(compared.rightOperand)
    // The value on the left, 0 on the right; 0 on the left is the mirror.
    let (value, mirrored): (ExprSyntax, Bool)
    if isZero(right) {
      (value, mirrored) = (left, false)
    } else if isZero(left) {
      (value, mirrored) = (right, true)
    } else {
      return nil
    }
    let proof = Proof(declaration: declaration, changeable: true)
    guard let why = whyUnsigned(value, proof: proof) else { return nil }
    // What the comparison gives when the value is 0, and when it's above 0.
    let sides: [Truth.Side?] = [nil, mirrored ? .less : .greater]
    let agrees = sides.allSatisfy { side in
      answer(before, side) == answer(candidate.replacement, side, after: after)
    }
    guard agrees else { return nil }
    return "equivalent: differs only when \(Guarded.plain(value)) is below 0. That can't happen "
      + "because \(why)."
  }

  /// What `written` gives with its sides equal (`side` `nil`) or on `side`.
  private static func answer(
    _ written: String, _ side: Truth.Side?, after: ((Truth.Side) -> Bool)? = nil
  ) -> Bool? {
    if let after, !Truth.ordered.contains(written) {
      // `true` or `false`: the same whatever the value.
      return after(.less)
    }
    guard let side else {
      switch written {
      case "<=", ">=", "==": return true
      case "<", ">", "!=": return false
      default: return nil
      }
    }
    return Truth.holds(written, side)
  }

  private static func isZero(_ expression: ExprSyntax) -> Bool {
    expression.as(IntegerLiteralExprSyntax.self)?.literal.text == "0"
  }

  /// Why `expression` can't be below 0, in words, or `nil` when the source doesn't prove it.
  private static func whyUnsigned(_ expression: ExprSyntax, proof: Proof) -> String? {
    let expression = Guarded.unparenthesized(expression)
    if let type = proof.integerType(of: expression), unsigned.contains(type) {
      let what = expression.is(MemberAccessExprSyntax.self) ? " field" : ""
      return "`\(Guarded.plain(expression))` is a `\(type)`\(what)"
    }
    if let type = madeUnsigned(expression) { return "it's made a `\(type)`" }
    if let operands = arithmeticOperands(expression) {
      let literals = operands.filter { $0.is(IntegerLiteralExprSyntax.self) }.count
      let proved = operands.allSatisfy {
        $0.is(IntegerLiteralExprSyntax.self) || whyUnsigned($0, proof: proof) != nil
      }
      if literals < 2, proved {
        return "it's arithmetic on unsigned values, which can't go below 0"
      }
    }
    return nil
  }

  /// The unsigned type `expression` makes a value: `UInt(x)`.
  private static func madeUnsigned(_ expression: ExprSyntax) -> String? {
    guard let call = expression.as(FunctionCallExprSyntax.self), call.trailingClosure == nil,
      let type = call.calledExpression.as(DeclReferenceExprSyntax.self)?.baseName.text,
      unsigned.contains(type)
    else { return nil }
    return type
  }

  /// The two operands of arithmetic, when `expression` is some.
  private static func arithmeticOperands(_ expression: ExprSyntax) -> [ExprSyntax]? {
    let arithmetic = ["+", "-", "*", "/", "%", "&+", "&-", "&*", "&", "|", "^", ">>", "<<"]
    guard let infix = expression.as(InfixOperatorExprSyntax.self),
      let written = Guarded.operatorText(infix), arithmetic.contains(written)
    else { return nil }
    return [infix.leftOperand, infix.rightOperand].map(Guarded.unparenthesized)
  }
}
