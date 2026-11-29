//! What the site finder, `synsites`, says of a file: its mutants' changes and the arms they're
//! written in, as `ARCHITECTURE.md`'s "The site finder" sets out. The engine refuses a schema it
//! wasn't built for, rather than misread one.

use std::fmt;

use serde_json::Value;

/// The schema this engine reads.
pub const SCHEMA: u64 = 1;

/// The bytes of the file a thing spans, from 0, `end` the byte after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    /// The first byte.
    pub start: usize,
    /// The byte after the last.
    pub end: usize,
}

impl Span {
    /// Whether `other` is inside this span, the same bytes included.
    pub fn holds(&self, other: Span) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

/// How an arm is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shape {
    /// A whole statement, in an `if`.
    Statement,
    /// A local's value, in an `if` that is the value.
    Initializer,
    /// A condition, in a ternary.
    Condition,
    /// No arm: the replacement is written at the site's start.
    Insert,
}

/// The declaration whose body holds a site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// `function`, `initializer`, `deinitializer` or `accessor`.
    pub kind: String,
    /// The types it's in and its own name, `Logger.handler.set`.
    pub name: String,
    /// Its bytes.
    pub span: Span,
    /// Whether it's `@inlinable`.
    pub inlinable: bool,
}

/// One mutant, as the finder made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// The operator's id, `mutastic/boundary`.
    pub operator: String,
    /// Where the caret starts, from 1.
    pub line: usize,
    /// Its column, in characters, from 1.
    pub column: usize,
    /// The bytes the change replaces: empty for an insert.
    pub change: Span,
    /// What those bytes hold.
    pub original: String,
    /// What goes there instead; an insert's `{n}` is its switch's number.
    pub replacement: String,
    /// The bytes to underline.
    pub caret: Span,
    /// How the mutant's arm is written, and its bytes.
    pub shape: Shape,
    /// The arm's bytes.
    pub arm: Span,
    /// The declaration it's in.
    pub scope: Scope,
    /// The innermost closure it's in.
    pub closure: Option<Span>,
    /// For an insert, the code it's about.
    pub subject: Option<String>,
    /// Why it's made but not run.
    pub arid: Option<String>,
}

/// A file, as the finder read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSites {
    /// The path, as given to the finder.
    pub file: String,
    /// Its mutants, in the order read.
    pub sites: Vec<Site>,
    /// Why the whole file is skipped: its code and the sentence.
    pub skipped: Option<(String, String)>,
    /// Mutants not made for code in an `#if` branch this build doesn't compile.
    pub inactive: u64,
    /// Mutants not made because their declaration doesn't parse.
    pub unparsed: u64,
}

/// Why a line of the finder's isn't read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// Not JSON.
    NotJson(String),
    /// A schema this engine wasn't built for.
    Schema(Option<u64>),
    /// A field missing, or of another type.
    Field(&'static str),
}

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unreadable::NotJson(error) => {
                write!(f, "the site finder printed a line that isn't JSON: {error}")
            }
            Unreadable::Schema(Some(schema)) => write!(
                f,
                "the site finder writes schema {schema}, and this engine reads {SCHEMA}"
            ),
            Unreadable::Schema(None) => write!(f, "the site finder's line names no schema"),
            Unreadable::Field(field) => write!(
                f,
                "the site finder's line has no `{field}` as the schema says"
            ),
        }
    }
}

/// Every file of the finder's output, one line each.
pub fn read(output: &str) -> Result<Vec<FileSites>, Unreadable> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(read_file)
        .collect()
}

/// One file's line.
pub fn read_file(line: &str) -> Result<FileSites, Unreadable> {
    let value: Value =
        serde_json::from_str(line).map_err(|error| Unreadable::NotJson(error.to_string()))?;
    let schema = value["schema"].as_u64();
    if schema != Some(SCHEMA) {
        return Err(Unreadable::Schema(schema));
    }
    let skipped = value.get("skipped").map(|skipped| {
        (
            skipped["code"].as_str().unwrap_or_default().to_owned(),
            skipped["reason"].as_str().unwrap_or_default().to_owned(),
        )
    });
    let sites = match value.get("sites") {
        Some(Value::Array(sites)) => sites.iter().map(site).collect::<Result<_, _>>()?,
        _ if skipped.is_some() => Vec::new(),
        _ => return Err(Unreadable::Field("sites")),
    };
    Ok(FileSites {
        file: text(&value, "file")?,
        sites,
        skipped,
        inactive: value["inactive"].as_u64().unwrap_or(0),
        unparsed: value["unparsed"].as_u64().unwrap_or(0),
    })
}

fn site(value: &Value) -> Result<Site, Unreadable> {
    let arm = &value["arm"];
    let scope = &value["scope"];
    Ok(Site {
        operator: text(value, "operator")?,
        line: number(value, "line")?,
        column: number(value, "column")?,
        change: span(value, "start")?,
        original: text(value, "original")?,
        replacement: text(value, "replacement")?,
        caret: span(&value["caret"], "caret")?,
        shape: shape(arm)?,
        arm: span(arm, "arm")?,
        scope: Scope {
            kind: text(scope, "kind")?,
            name: text(scope, "name")?,
            span: span(scope, "scope")?,
            inlinable: scope["inlinable"].as_bool().unwrap_or(false),
        },
        closure: value
            .get("closure")
            .map(|closure| span(closure, "closure"))
            .transpose()?,
        subject: value["subject"].as_str().map(str::to_owned),
        arid: value["arid"].as_str().map(str::to_owned),
    })
}

fn shape(arm: &Value) -> Result<Shape, Unreadable> {
    match arm["shape"].as_str() {
        Some("statement") => Ok(Shape::Statement),
        Some("initializer") => Ok(Shape::Initializer),
        Some("condition") => Ok(Shape::Condition),
        Some("insert") => Ok(Shape::Insert),
        _ => Err(Unreadable::Field("arm.shape")),
    }
}

fn text(value: &Value, field: &'static str) -> Result<String, Unreadable> {
    value[field]
        .as_str()
        .map(str::to_owned)
        .ok_or(Unreadable::Field(field))
}

fn number(value: &Value, field: &'static str) -> Result<usize, Unreadable> {
    value[field]
        .as_u64()
        .and_then(|number| usize::try_from(number).ok())
        .ok_or(Unreadable::Field(field))
}

/// `value`'s `start` and `end`, named `field` when one is missing.
fn span(value: &Value, field: &'static str) -> Result<Span, Unreadable> {
    let start = value["start"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok());
    let end = value["end"].as_u64().and_then(|n| usize::try_from(n).ok());
    match (start, end) {
        (Some(start), Some(end)) if start <= end => Ok(Span { start, end }),
        _ => Err(Unreadable::Field(field)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_schema_this_engine_wasnt_built_for_is_refused() {
        assert_eq!(
            read_file(r#"{"schema": 2, "file": "a.swift", "sites": []}"#),
            Err(Unreadable::Schema(Some(2)))
        );
    }

    #[test]
    fn a_skipped_file_has_no_sites() {
        let file = read_file(
            r#"{"schema": 1, "file": "._a.swift", "skipped": {"code": "apple-double", "reason": "An AppleDouble file."}, "inactive": 0, "unparsed": 0}"#,
        )
        .unwrap_or_else(|error| panic!("{error}"));
        assert!(file.sites.is_empty());
        assert_eq!(
            file.skipped.map(|(code, _)| code).as_deref(),
            Some("apple-double")
        );
    }
}
