//! The old-style property list `project.pbxproj` is written in, as Xcode writes it: dictionaries
//! `{ key = value; }`, arrays `( a, b, )`, strings quoted or bare, data `<0fab>`, and comments,
//! which Xcode uses to name what an id stands for and which mean nothing.

use std::collections::BTreeMap;

/// A value in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    String(String),
    Array(Vec<Value>),
    Dictionary(BTreeMap<String, Value>),
    Data(Vec<u8>),
}

impl Value {
    /// The string this is, if it's one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    /// The dictionary this is, if it's one.
    pub fn as_dictionary(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Dictionary(entries) => Some(entries),
            _ => None,
        }
    }

    /// The array this is, if it's one.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The value at `key`, when this is a dictionary that has one.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_dictionary()?.get(key)
    }

    /// The string at `key`.
    pub fn str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    /// The strings in the array at `key`; none when there's no array.
    pub fn strs(&self, key: &str) -> Vec<&str> {
        self.get(key)
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    }
}

/// Why the text isn't a property list, and where: the line, from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub reason: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "line {}: {}", self.line, self.reason)
    }
}

/// The value `text` holds, all of it.
pub fn parse(text: &str) -> Result<Value, Error> {
    let mut reader = Reader {
        text: text.as_bytes(),
        at: 0,
    };
    let value = reader.value()?;
    reader.skip();
    if reader.at < reader.text.len() {
        return Err(reader.error("more after the value"));
    }
    Ok(value)
}

/// `value` as an XML property list, which Xcode reads as well as the one it writes.
pub fn xml(value: &Value) -> String {
    let mut out =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n".to_owned();
    write_xml(value, &mut out);
    out.push_str("</plist>\n");
    out
}

fn write_xml(value: &Value, out: &mut String) {
    match value {
        Value::String(text) => element("string", text, out),
        Value::Array(items) => {
            out.push_str("<array>\n");
            for item in items {
                write_xml(item, out);
            }
            out.push_str("</array>\n");
        }
        Value::Dictionary(entries) => {
            out.push_str("<dict>\n");
            for (key, value) in entries {
                element("key", key, out);
                write_xml(value, out);
            }
            out.push_str("</dict>\n");
        }
        Value::Data(bytes) => element("data", &base64(bytes), out),
    }
}

fn element(name: &str, text: &str, out: &mut String) {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    out.push_str(&format!("<{name}>{text}</{name}>\n"));
}

/// `bytes` in base 64, as an XML list writes data.
fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let bits = (0..3).fold(0_u32, |bits, at| {
            bits << 8 | u32::from(three.get(at).copied().unwrap_or(0))
        });
        for digit in 0..4 {
            let index = usize::try_from(bits >> (18 - 6 * digit) & 63).unwrap_or(0);
            out.push(if digit > three.len() {
                '='
            } else {
                char::from(DIGITS[index])
            });
        }
    }
    out
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn error(&self, reason: &str) -> Error {
        let line = 1 + self.text[..self.at.min(self.text.len())]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count();
        Error {
            line,
            reason: reason.to_owned(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    /// Past white space and comments.
    fn skip(&mut self) {
        loop {
            while self.peek().is_some_and(|byte| byte.is_ascii_whitespace()) {
                self.at += 1;
            }
            let rest = &self.text[self.at..];
            if rest.starts_with(b"//") {
                self.past_line_end();
            } else if rest.starts_with(b"/*") {
                let end = rest[2..]
                    .windows(2)
                    .position(|pair| pair == b"*/")
                    .map_or(self.text.len(), |end| self.at + 2 + end + 2);
                self.at = end;
            } else {
                return;
            }
        }
    }

    fn past_line_end(&mut self) {
        while self.peek().is_some_and(|byte| byte != b'\n') {
            self.at += 1;
        }
    }

    /// An octal escape's value, its first digit `first` already read and up to two more after.
    fn octal(&mut self, first: u8) -> u8 {
        let mut code = u32::from(first - b'0');
        for _ in 0..2 {
            let Some(digit @ b'0'..=b'7') = self.peek() else {
                break;
            };
            code = code * 8 + u32::from(digit - b'0');
            self.at += 1;
        }
        u8::try_from(code).unwrap_or(b'?')
    }

    fn expect(&mut self, byte: u8) -> Result<(), Error> {
        self.skip();
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.error(&format!("expected {}", byte as char)))
        }
    }

    fn value(&mut self) -> Result<Value, Error> {
        self.skip();
        match self.peek() {
            Some(b'{') => self.dictionary(),
            Some(b'(') => self.array(),
            Some(b'<') => self.data(),
            Some(b'"' | b'\'') => self.quoted().map(Value::String),
            Some(byte) if bare(byte) => Ok(Value::String(self.bare())),
            Some(_) => Err(self.error("not a value")),
            None => Err(self.error("the text ends before a value")),
        }
    }

    fn dictionary(&mut self) -> Result<Value, Error> {
        self.at += 1;
        let mut entries = BTreeMap::new();
        loop {
            self.skip();
            if self.peek() == Some(b'}') {
                self.at += 1;
                return Ok(Value::Dictionary(entries));
            }
            let Value::String(key) = self.value()? else {
                return Err(self.error("a dictionary's key isn't a string"));
            };
            self.expect(b'=')?;
            let value = self.value()?;
            self.expect(b';')?;
            entries.insert(key, value);
        }
    }

    fn array(&mut self) -> Result<Value, Error> {
        self.at += 1;
        let mut items = Vec::new();
        loop {
            self.skip();
            if self.peek() == Some(b')') {
                self.at += 1;
                return Ok(Value::Array(items));
            }
            items.push(self.value()?);
            self.skip();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b')') => {}
                _ => return Err(self.error("expected , or ) in an array")),
            }
        }
    }

    fn data(&mut self) -> Result<Value, Error> {
        self.at += 1;
        let mut digits = Vec::new();
        loop {
            match self.peek() {
                Some(b'>') => {
                    self.at += 1;
                    break;
                }
                Some(byte) if byte.is_ascii_hexdigit() => digits.push(byte),
                Some(byte) if byte.is_ascii_whitespace() => {}
                _ => return Err(self.error("data holds what isn't hex")),
            }
            self.at += 1;
        }
        if digits.len() % 2 == 1 {
            return Err(self.error("data has an odd number of hex digits"));
        }
        let bytes = digits
            .chunks(2)
            .map(|pair| {
                let text = std::str::from_utf8(pair).unwrap_or("00");
                u8::from_str_radix(text, 16).unwrap_or_default()
            })
            .collect();
        Ok(Value::Data(bytes))
    }

    fn bare(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(bare) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[start..self.at]).into_owned()
    }

    /// A quoted string, its escapes read: `\n`, `\t`, `\"`, `\\`, `\Uxxxx` and octal.
    fn quoted(&mut self) -> Result<String, Error> {
        let Some(quote) = self.peek() else {
            return Err(self.error("the text ends before a string"));
        };
        self.at += 1;
        let mut bytes = Vec::new();
        loop {
            let Some(byte) = self.peek() else {
                return Err(self.error("a string isn't closed"));
            };
            self.at += 1;
            if byte == quote {
                break;
            }
            if byte != b'\\' {
                bytes.push(byte);
                continue;
            }
            let Some(escaped) = self.peek() else {
                return Err(self.error("a string ends in a \\"));
            };
            self.at += 1;
            match escaped {
                b'n' => bytes.push(b'\n'),
                b't' => bytes.push(b'\t'),
                b'r' => bytes.push(b'\r'),
                b'a' => bytes.push(0x07),
                b'b' => bytes.push(0x08),
                b'f' => bytes.push(0x0c),
                b'v' => bytes.push(0x0b),
                b'U' => {
                    let digits = self.text.get(self.at..self.at + 4).unwrap_or_default();
                    let code = std::str::from_utf8(digits)
                        .ok()
                        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
                        .and_then(char::from_u32)
                        .ok_or_else(|| self.error("a \\U isn't four hex digits"))?;
                    self.at += 4;
                    bytes.extend_from_slice(code.encode_utf8(&mut [0; 4]).as_bytes());
                }
                b'0'..=b'7' => bytes.push(self.octal(escaped)),
                other => bytes.push(other),
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// What a bare string is made of, as Xcode writes them: ids, names, paths, versions.
fn bare(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_$/:.-+".contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(text: &str) -> Value {
        Value::String(text.to_owned())
    }

    #[test]
    fn reads_what_xcode_writes() {
        let text = "// !$*UTF8*$!\n{\n\tarchiveVersion = 1;\n\tclasses = {\n\t};\n\tobjectVersion \
                    = 77;\n\tobjects = {\n/* Begin PBXProject section */\n\t\tAB12 /* Project \
                    object */ = {isa = PBXProject; targets = (\n\t\t\tCD34 /* App */,\n\t\t); \
                    name = \"My App\"; };\n\t};\n\trootObject = AB12 /* Project object */;\n}\n";
        let value = parse(text).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(value.str("objectVersion"), Some("77"));
        assert_eq!(value.str("rootObject"), Some("AB12"));
        let project = value.get("objects").and_then(|objects| objects.get("AB12"));
        assert_eq!(project.and_then(|p| p.str("isa")), Some("PBXProject"));
        assert_eq!(project.map(|p| p.strs("targets")), Some(vec!["CD34"]));
        assert_eq!(project.and_then(|p| p.str("name")), Some("My App"));
        assert_eq!(
            value.get("classes"),
            Some(&Value::Dictionary(BTreeMap::new()))
        );
    }

    #[test]
    fn writes_a_list_as_xml() {
        let value =
            parse("{ a = (x, \"<y>\"); b = <0fa1ff00>; }").unwrap_or_else(|e| panic!("{e}"));
        let written = xml(&value).replace('\n', "");
        assert!(
            written.ends_with(
                "<plist version=\"1.0\"><dict><key>a</key><array><string>x</string>\
                 <string>&lt;y&gt;</string></array><key>b</key><data>D6H/AA==</data></dict></plist>"
            ),
            "{written}"
        );
    }

    #[test]
    fn reads_a_strings_escapes_and_data() {
        let value = parse(r#"{ a = "x\"y\\z\n\U00e9\101"; b = <0fA1 ff>; c = 'single'; }"#)
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(value.get("a"), Some(&string("x\"y\\z\néA")));
        assert_eq!(value.get("b"), Some(&Value::Data(vec![0x0f, 0xa1, 0xff])));
        assert_eq!(value.get("c"), Some(&string("single")));
    }

    #[test]
    fn says_where_the_text_stops_being_a_list() {
        let error = parse("{\n a = b;\n c = ;\n}").err();
        assert_eq!(error.map(|error| error.line), Some(3));
        assert!(parse("{ a = \"open; }").is_err());
        assert!(parse("{ a = b; } x").is_err());
        assert!(parse("( a, b )").is_ok());
    }
}
