//! Code as a mutant's id reads it: each run of whitespace and comments squeezed to one space, and
//! none at either end, as the Rust edition reads its tokens. So a condition broken over two lines,
//! a comment added inside it, or more spaces where there were some, keeps its mutants' ids; spaces
//! added where there were none (`a<b` to `a < b`) are a change, as in the Rust edition. A string
//! literal is kept as it's written, spaces and all, since what it holds is what the code does.

/// `code` with each run of whitespace and comments outside a string literal as one space.
pub fn squeezed(code: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let mut out = String::new();
    let mut gap = false;
    let mut at = 0;
    while at < chars.len() {
        if let Some(after) = trivia(&chars, at) {
            gap = true;
            at = after;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        at = match literal_open(&chars, at) {
            Some(open) => literal(&chars, at, open, &mut out),
            None => {
                out.push(chars[at]);
                at + 1
            }
        };
    }
    out
}

/// Where whitespace or a comment starting at `at` ends, or `None` when there's none there.
fn trivia(chars: &[char], at: usize) -> Option<usize> {
    if chars[at].is_whitespace() {
        return Some(at + 1);
    }
    match (chars[at], chars.get(at + 1)) {
        ('/', Some('/')) => Some(
            chars[at..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(chars.len(), |end| at + end),
        ),
        ('/', Some('*')) => Some(block_comment_end(chars, at)),
        _ => None,
    }
}

/// Where a `/* … */` comment starting at `at` ends, past its close: they nest in Swift.
fn block_comment_end(chars: &[char], at: usize) -> usize {
    let mut depth = 0;
    let mut i = at;
    while i < chars.len() {
        match (chars[i], chars.get(i + 1)) {
            ('/', Some('*')) => {
                depth += 1;
                i += 2;
            }
            ('*', Some('/')) => {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i;
                }
            }
            _ => i += 1,
        }
    }
    chars.len()
}

/// A literal's opening: its `#`s, and whether it's a string (`"`, `"""`) or a regex (`#/`).
#[derive(Clone, Copy)]
struct Open {
    hashes: usize,
    quotes: usize,
    regex: bool,
}

fn literal_open(chars: &[char], at: usize) -> Option<Open> {
    let hashes = chars[at..].iter().take_while(|c| **c == '#').count();
    let next = chars.get(at + hashes)?;
    if *next == '/' && hashes > 0 {
        return Some(Open {
            hashes,
            quotes: 0,
            regex: true,
        });
    }
    if *next != '"' {
        return None;
    }
    let three = chars[at + hashes..].starts_with(&['"'; 3]);
    Some(Open {
        hashes,
        quotes: if three { 3 } else { 1 },
        regex: false,
    })
}

/// Copies the literal opened at `at` as it's written, and says where it ends. An interpolation's
/// code, `\(…)`, is copied as it's written too, strings inside it and all.
fn literal(chars: &[char], at: usize, open: Open, out: &mut String) -> usize {
    let opening = open.hashes + if open.regex { 1 } else { open.quotes };
    out.extend(&chars[at..at + opening]);
    let mut i = at + opening;
    while i < chars.len() {
        if let Some(after) = closes(chars, i, open) {
            out.extend(&chars[i..after]);
            return after;
        }
        if let Some(after) = escape(chars, i, open, out) {
            i = after;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    i
}

/// Copies the escape at `i` in the literal, an interpolation's code with it, and says where it
/// ends, or `None` when there's no escape there. A regex's escapes take no `#`s; a string's take
/// as many as it opened with.
fn escape(chars: &[char], i: usize, open: Open, out: &mut String) -> Option<usize> {
    let hashes = if open.regex { 0 } else { open.hashes };
    let after = i + 1 + hashes;
    let escapes =
        chars[i] == '\\' && after < chars.len() && chars[i + 1..after].iter().all(|c| *c == '#');
    if !escapes {
        return None;
    }
    out.extend(&chars[i..=after]);
    Some(if !open.regex && chars[after] == '(' {
        interpolation(chars, after + 1, out)
    } else {
        after + 1
    })
}

/// Where the literal closes at `i`, past its close, or `None` when it doesn't there.
fn closes(chars: &[char], i: usize, open: Open) -> Option<usize> {
    let (mark, count) = if open.regex {
        ('/', 1)
    } else {
        ('"', open.quotes)
    };
    let end = i + count + open.hashes;
    let shut = end <= chars.len()
        && chars[i..i + count].iter().all(|c| *c == mark)
        && chars[i + count..end].iter().all(|c| *c == '#');
    shut.then_some(end)
}

/// Copies an interpolation's code from `from`, just past its `(`, through its `)`.
fn interpolation(chars: &[char], from: usize, out: &mut String) -> usize {
    let mut depth = 1;
    let mut i = from;
    while i < chars.len() {
        if let Some(open) = literal_open(chars, i) {
            i = literal(chars, i, open, out);
            continue;
        }
        out.push(chars[i]);
        match chars[i] {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::squeezed;

    #[test]
    fn a_line_break_a_comment_and_more_spaces_are_one_space() {
        assert_eq!(squeezed("total >= 100"), "total >= 100");
        assert_eq!(squeezed("total\n      >= 100"), "total >= 100");
        assert_eq!(squeezed("total >= /* the threshold */ 100"), "total >= 100");
        assert_eq!(squeezed("total  >=  100"), "total >= 100");
        assert_eq!(squeezed("total >= 100 // big\n"), "total >= 100");
        assert_eq!(squeezed("a /* x /* nested */ y */ + b"), "a + b");
    }

    #[test]
    fn spaces_added_where_there_were_none_are_a_change() {
        assert_ne!(squeezed("a<b"), squeezed("a < b"));
    }

    #[test]
    fn a_string_is_kept_as_written() {
        assert_eq!(squeezed(r#"name == "a  b""#), r#"name == "a  b""#);
        assert_eq!(squeezed(r#"s == "a // b""#), r#"s == "a // b""#);
        assert_eq!(squeezed(r#"s == "say \"x  y\"""#), r#"s == "say \"x  y\"""#);
        assert_eq!(squeezed("s == #\"a \" b\"#  "), "s == #\"a \" b\"#");
        assert_eq!(
            squeezed("s == \"\"\"\n  a  b\n  \"\"\""),
            "s == \"\"\"\n  a  b\n  \"\"\""
        );
    }

    #[test]
    fn code_cut_off_anywhere_never_panics() {
        let code = "f(#\"a \\#(x) \"#, \"\"\"\n  b \\(g(\"c\")) \\\" \n\"\"\", #/d\\/e/#) /* h /* i */ */ // j\n\"\"";
        let chars: Vec<char> = code.chars().collect();
        for end in 0..=chars.len() {
            let cut: String = chars[..end].iter().collect();
            let _ = squeezed(&cut);
        }
    }

    #[test]
    fn an_empty_string_at_the_end_is_one_string() {
        assert_eq!(squeezed("name  ==  \"\""), "name == \"\"");
        assert_eq!(squeezed("f(\"\",  \"\")"), "f(\"\", \"\")");
    }

    #[test]
    fn an_interpolation_is_kept_with_its_string() {
        assert_eq!(
            squeezed(r#"s == "a \(f("x  y"))  b"  &&  ok"#),
            r#"s == "a \(f("x  y"))  b" && ok"#
        );
    }

    #[test]
    fn a_regex_literal_is_kept_as_written() {
        assert_eq!(squeezed("s.contains(#/a  b/#)"), "s.contains(#/a  b/#)");
        assert_eq!(
            squeezed("s.contains(#/a\\/  b/#)  "),
            "s.contains(#/a\\/  b/#)"
        );
    }
}
