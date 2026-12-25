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
    /// Why it's made but not run as it can't change what the code does.
    pub equivalent: Option<String>,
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
    /// The signature of each function that holds a site.
    pub functions: Vec<Signature>,
}

/// A parameter as a call writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// The argument label; none for `_`.
    pub label: Option<String>,
    /// Its name inside the body.
    pub name: String,
    /// Its type as written.
    pub type_name: String,
    pub has_default: bool,
}

/// The type a method is on, and how a test makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    /// `struct`, `class`, `enum`, `actor` or `extension`.
    pub kind: String,
    /// Its name as a call writes it: `Outer.Inner` for a type nested in another.
    pub name: String,
    /// Each initializer, by its parameters: a struct's memberwise one when it declares none.
    pub initializers: Vec<Vec<Parameter>>,
}

/// A function that holds a site: what a test needs to call it, and where its body opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// The scope's name, `Pricing.discount(total:)`.
    pub name: String,
    /// Its own name, `discount`.
    pub base: String,
    pub parameters: Vec<Parameter>,
    /// What it gives back, as written; none for `Void`.
    pub returns: Option<String>,
    pub is_static: bool,
    pub is_public: bool,
    /// A test can't call it, even with `@testable import`: it, or a type it's in, is `private` or
    /// `fileprivate`, or it's declared inside a function.
    pub is_hidden: bool,
    /// The actor it says it runs on.
    pub isolation: Isolation,
    /// `throws`, `async`.
    pub effects: Vec<String>,
    pub owner: Option<Owner>,
    /// The byte after its body's `{`.
    pub body_open: usize,
    /// Where its body's one expression starts, when the body returns it without a `return`.
    pub returns_at: Option<usize>,
    /// Its parameters a card's fix may name as inputs (decision 78), by the name the body uses:
    /// each that isn't `inout` and that the body neither assigns nor binds again.
    pub inputs: Vec<String>,
}

/// The actor a function runs on, as it or a type it's in says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Isolation {
    /// `@MainActor`: a test calls it from there.
    MainActor,
    /// `nonisolated`: from anywhere.
    None,
    /// It doesn't say: an actor's own is on it, and the target decides for another.
    #[default]
    Unsaid,
}

impl Signature {
    /// Its whole-number parameters, by name and type: the ones a recorder writes. Not one called
    /// `_`, which the body has no name for.
    pub fn numbers(&self) -> Vec<(String, String)> {
        self.parameters
            .iter()
            .filter(|parameter| parameter.name != "_" && is_whole_number(&parameter.type_name))
            .map(|parameter| (parameter.name.clone(), parameter.type_name.clone()))
            .collect()
    }
}

/// Whether `type_name` is one of Swift's integer types.
pub fn is_whole_number(type_name: &str) -> bool {
    matches!(
        type_name,
        "Int"
            | "Int8"
            | "Int16"
            | "Int32"
            | "Int64"
            | "UInt"
            | "UInt8"
            | "UInt16"
            | "UInt32"
            | "UInt64"
    )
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
        functions: match value.get("functions") {
            Some(Value::Array(functions)) => {
                functions.iter().map(signature).collect::<Result<_, _>>()?
            }
            _ => Vec::new(),
        },
    })
}

fn signature(value: &Value) -> Result<Signature, Unreadable> {
    let owner = match value.get("owner") {
        Some(owner) if !owner.is_null() => Some(Owner {
            kind: text(owner, "kind")?,
            name: text(owner, "name")?,
            initializers: owner["initializers"]
                .as_array()
                .map(|all| all.iter().map(parameters).collect::<Result<Vec<_>, _>>())
                .transpose()?
                .unwrap_or_default(),
        }),
        _ => None,
    };
    Ok(Signature {
        name: text(value, "name")?,
        base: text(value, "base")?,
        parameters: parameters(&value["parameters"])?,
        returns: value["returns"].as_str().map(str::to_owned),
        is_static: value["isStatic"].as_bool().unwrap_or(false),
        is_public: value["isPublic"].as_bool().unwrap_or(false),
        is_hidden: value["isHidden"].as_bool().unwrap_or(false),
        isolation: match value["isolation"].as_str() {
            Some("MainActor") => Isolation::MainActor,
            Some("nonisolated") => Isolation::None,
            _ => Isolation::Unsaid,
        },
        effects: value["effects"]
            .as_array()
            .map(|effects| {
                effects
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
        owner,
        body_open: number(value, "bodyOpen")?,
        returns_at: value["returnsAt"]
            .as_u64()
            .and_then(|at| usize::try_from(at).ok()),
        inputs: value["inputs"]
            .as_array()
            .map(|inputs| {
                inputs
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn parameters(value: &Value) -> Result<Vec<Parameter>, Unreadable> {
    let Some(all) = value.as_array() else {
        return Err(Unreadable::Field("parameters"));
    };
    all.iter()
        .map(|parameter| {
            Ok(Parameter {
                label: parameter["label"].as_str().map(str::to_owned),
                name: text(parameter, "name")?,
                type_name: text(parameter, "type")?,
                has_default: parameter["hasDefault"].as_bool().unwrap_or(false),
            })
        })
        .collect()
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
        equivalent: value["equivalent"].as_str().map(str::to_owned),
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

    /// `_: Int` has no name in the body, and `Int...` is an array there.
    #[test]
    fn a_recorder_writes_only_the_numbers_a_body_can_name() {
        let parameter = |name: &str, type_name: &str| Parameter {
            label: None,
            name: name.to_owned(),
            type_name: type_name.to_owned(),
            has_default: false,
        };
        let signature = Signature {
            name: "fee(_:_:_:)".to_owned(),
            base: "fee".to_owned(),
            parameters: vec![
                parameter("_", "Int"),
                parameter("all", "Int..."),
                parameter("items", "Int"),
            ],
            returns: None,
            is_static: false,
            is_public: true,
            is_hidden: false,
            isolation: Isolation::Unsaid,
            effects: Vec::new(),
            owner: None,
            body_open: 0,
            returns_at: None,
            inputs: Vec::new(),
        };
        assert_eq!(
            signature.numbers(),
            [("items".to_owned(), "Int".to_owned())]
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
