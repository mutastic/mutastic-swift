//! The XML Xcode writes its schemes and workspaces in: elements and their attributes, nested.
//! Text between elements, comments, the declaration and processing instructions mean nothing to
//! what's read from them, and are passed over.

use std::collections::BTreeMap;

/// An element: its name, its attributes, and the elements inside it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    pub name: String,
    pub attributes: BTreeMap<String, String>,
    pub children: Vec<Element>,
}

impl Element {
    /// The attribute `name`'s value.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    /// The first element inside this one called `name`.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Every element inside this one called `name`, in order.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.children.iter().filter(move |child| child.name == name)
    }

    /// Every element below this one, at any depth, called `name`, in document order.
    pub fn descendants<'a>(&'a self, name: &str) -> Vec<&'a Element> {
        let mut found = Vec::new();
        for child in &self.children {
            if child.name == name {
                found.push(child);
            }
            found.extend(child.descendants(name));
        }
        found
    }
}

/// The document's root element.
pub fn parse(text: &str) -> Result<Element, String> {
    let mut reader = Reader { text, at: 0 };
    reader.misc()?;
    let root = reader.element()?;
    reader.misc()?;
    if reader.at < text.len() {
        return Err(reader.error("more after the root element"));
    }
    Ok(root)
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn error(&self, reason: &str) -> String {
        let line = 1 + self.text[..self.at].matches('\n').count();
        format!("line {line}: {reason}")
    }

    fn skip_space(&mut self) {
        let trimmed = self.rest().trim_start();
        self.at = self.text.len() - trimmed.len();
    }

    /// Past what isn't an element: white space, comments, `<?…?>` and `<!DOCTYPE …>`.
    fn misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_space();
            if self.rest().starts_with("<?") {
                self.past("?>")?;
            } else if self.rest().starts_with("<!--") {
                self.past("-->")?;
            } else if self.rest().starts_with("<!") {
                self.past(">")?;
            } else {
                return Ok(());
            }
        }
    }

    /// Past the next `end`.
    fn past(&mut self, end: &str) -> Result<(), String> {
        let found = self
            .rest()
            .find(end)
            .ok_or_else(|| self.error(&format!("no {end}")))?;
        self.at += found + end.len();
        Ok(())
    }

    fn name(&mut self) -> String {
        let length = self
            .rest()
            .find(|c: char| c.is_whitespace() || "/>=".contains(c))
            .unwrap_or(self.rest().len());
        let name = self.rest()[..length].to_owned();
        self.at += length;
        name
    }

    fn element(&mut self) -> Result<Element, String> {
        if !self.rest().starts_with('<') {
            return Err(self.error("expected an element"));
        }
        self.at += 1;
        let mut element = Element {
            name: self.name(),
            ..Element::default()
        };
        if element.name.is_empty() {
            return Err(self.error("an element without a name"));
        }
        loop {
            self.skip_space();
            if self.rest().starts_with("/>") {
                self.at += 2;
                return Ok(element);
            }
            if self.rest().starts_with('>') {
                self.at += 1;
                break;
            }
            let (name, value) = self.attribute()?;
            element.attributes.insert(name, value);
        }
        loop {
            self.past_text();
            if self.rest().starts_with("</") {
                self.close(&element.name)?;
                return Ok(element);
            }
            if self.rest().starts_with("<!--") {
                self.past("-->")?;
            } else if self.rest().starts_with("<![CDATA[") {
                self.past("]]>")?;
            } else if self.rest().is_empty() {
                return Err(self.error(&format!("<{}> isn't closed", element.name)));
            } else {
                element.children.push(self.element()?);
            }
        }
    }

    /// Past `</name>`, which must close the element called `name`.
    fn close(&mut self, name: &str) -> Result<(), String> {
        self.at += 2;
        let closing = self.name();
        if closing != name {
            return Err(self.error(&format!("</{closing}> closes <{name}>")));
        }
        self.skip_space();
        self.past(">")
    }

    /// Past the text before the next tag.
    fn past_text(&mut self) {
        let length = self.rest().find('<').unwrap_or(self.rest().len());
        self.at += length;
    }

    fn attribute(&mut self) -> Result<(String, String), String> {
        let name = self.name();
        if name.is_empty() {
            return Err(self.error("an attribute without a name"));
        }
        self.skip_space();
        if !self.rest().starts_with('=') {
            return Err(self.error(&format!("{name} has no value")));
        }
        self.at += 1;
        self.skip_space();
        let quote = self
            .rest()
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')
            .ok_or_else(|| self.error(&format!("{name}'s value isn't quoted")))?;
        self.at += 1;
        let end = self
            .rest()
            .find(quote)
            .ok_or_else(|| self.error(&format!("{name}'s value isn't closed")))?;
        let value = unescaped(&self.rest()[..end]);
        self.at += end + 1;
        Ok((name, value))
    }
}

/// `text` with XML's entities read: `&quot;`, `&amp;`, `&lt;`, `&gt;`, `&apos;` and `&#10;`.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            break;
        };
        let entity = &rest[1..end];
        let read = match entity {
            "quot" => Some('"'),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|n| n.parse().ok()))
                .and_then(char::from_u32),
        };
        match read {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_elements_attributes_and_entities() {
        let text = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- a scheme -->\n<Scheme\n   \
                    LastUpgradeVersion = \"2700\"\n   version = '1.7'>\n   <TestAction>\n      \
                    <Testables>\n         <TestableReference skipped = \"NO\">\n            \
                    <BuildableReference BlueprintName = \"A &amp; B &quot;Tests&quot;&#10;\"/>\n  \
                    </TestableReference>\n      </Testables>\n   </TestAction>\n</Scheme>\n";
        let scheme = parse(text).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(scheme.name, "Scheme");
        assert_eq!(scheme.attribute("LastUpgradeVersion"), Some("2700"));
        assert_eq!(scheme.attribute("version"), Some("1.7"));
        let names: Vec<&str> = scheme
            .descendants("BuildableReference")
            .into_iter()
            .filter_map(|reference| reference.attribute("BlueprintName"))
            .collect();
        assert_eq!(names, ["A & B \"Tests\"\n"]);
    }

    #[test]
    fn says_where_it_stops_being_xml() {
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a x=1/>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("<a/><b/>").is_err());
        assert!(parse("<a>text <![CDATA[<b>]]> more</a>").is_ok());
    }
}
