//! Modelica 3.7 source models and declaration analysis for Intersect.

mod behavior;
mod declarations;
mod lexer;
mod linker;
mod model;
mod units;
mod writer;

pub use behavior::parse_result_reference;
pub use linker::{Analysis, Binding, BindingStatus, Declaration, Location, analyze};
pub use model::{
    ANALYSIS_RESOURCE, METAMODEL, compile_metamodel, from_intersect, to_intersect,
    to_linked_intersect,
};
pub use units::parse_unit;
pub use writer::{WriteError, write_modelica};

use lexer::{Kind, Token};
use serde::Serialize;
use std::{collections::BTreeMap, fmt};

/// UTF-8 byte range in the source resource.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Diagnostic {
    pub resource: String,
    pub span: Span,
    pub code: &'static str,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.resource, self.span.start, self.code, self.message
        )
    }
}

impl std::error::Error for Diagnostic {}

pub type ParseResult<T> = Result<T, Diagnostic>;

/// Values of authored features. Node classifiers and feature names are
/// validated against the Rcore package during materialization.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Feature {
    Text(String),
    Flag(bool),
    Texts(Vec<String>),
    Child(Box<Node>),
    Children(Vec<Node>),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Node {
    pub kind: String,
    pub span: Span,
    features: BTreeMap<String, Feature>,
}

impl Node {
    pub(crate) fn new(kind: impl Into<String>, start: usize) -> Self {
        Self {
            kind: kind.into(),
            span: Span { start, end: start },
            features: BTreeMap::new(),
        }
    }

    pub(crate) fn text(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.features
            .insert(name.into(), Feature::Text(value.into()));
        self
    }

    pub(crate) fn flag(mut self, name: &'static str, value: bool) -> Self {
        if value {
            self.features.insert(name.into(), Feature::Flag(value));
        }
        self
    }

    pub(crate) fn texts(mut self, name: &'static str, values: Vec<String>) -> Self {
        if !values.is_empty() {
            self.features.insert(name.into(), Feature::Texts(values));
        }
        self
    }

    pub(crate) fn child(mut self, name: &'static str, value: Node) -> Self {
        self.features
            .insert(name.into(), Feature::Child(Box::new(value)));
        self
    }

    pub(crate) fn children(mut self, name: &'static str, values: Vec<Node>) -> Self {
        if !values.is_empty() {
            self.features.insert(name.into(), Feature::Children(values));
        }
        self
    }

    pub(crate) fn finish(mut self, parser: &Parser<'_>) -> Self {
        self.span.end = parser.end().max(self.span.start);
        self
    }

    pub fn features(&self) -> &BTreeMap<String, Feature> {
        &self.features
    }

    pub fn get_text(&self, name: &str) -> Option<&str> {
        match self.features.get(name) {
            Some(Feature::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn get_flag(&self, name: &str) -> bool {
        matches!(self.features.get(name), Some(Feature::Flag(true)))
    }

    pub fn get_texts(&self, name: &str) -> &[String] {
        match self.features.get(name) {
            Some(Feature::Texts(texts)) => texts,
            _ => &[],
        }
    }

    pub fn get_child(&self, name: &str) -> Option<&Node> {
        match self.features.get(name) {
            Some(Feature::Child(node)) => Some(node),
            _ => None,
        }
    }

    pub fn get_children(&self, name: &str) -> &[Node] {
        match self.features.get(name) {
            Some(Feature::Children(nodes)) => nodes,
            _ => &[],
        }
    }

    pub fn children_in_features(&self) -> impl Iterator<Item = &Node> {
        self.features.values().flat_map(|value| match value {
            Feature::Child(node) => std::slice::from_ref(node.as_ref()),
            Feature::Children(nodes) => nodes,
            _ => &[],
        })
    }

    /// Compare authored structure while allowing the source locations to move.
    pub fn structurally_eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.features.len() == other.features.len()
            && self.features.iter().zip(&other.features).all(
                |((name, value), (other_name, other_value))| {
                    name == other_name
                        && match (value, other_value) {
                            (Feature::Child(a), Feature::Child(b)) => a.structurally_eq(b),
                            (Feature::Children(a), Feature::Children(b)) => {
                                a.len() == b.len()
                                    && a.iter().zip(b).all(|(a, b)| a.structurally_eq(b))
                            }
                            _ => value == other_value,
                        }
                },
            )
    }
}

/// An authored model and its original source text.
#[derive(Debug)]
pub struct Document {
    resource: String,
    root: Node,
    source: String,
}

impl Document {
    pub fn resource(&self) -> &str {
        &self.resource
    }

    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Return the complete original text, including comments and layout.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Emit the typed document as Modelica, checking the reconstructed graph.
    pub fn to_modelica(&self) -> Result<String, WriteError> {
        write_modelica(&self.root)
    }
}

pub fn parse(resource: &str, source: &str) -> ParseResult<Document> {
    let tokens = lexer::lex(resource, source)?;
    let root = Parser {
        resource,
        source,
        tokens: &tokens,
        cursor: 0,
        depth: 0,
    }
    .stored_definition()?;
    Ok(Document {
        resource: resource.into(),
        root,
        source: source.into(),
    })
}

struct Parser<'a> {
    resource: &'a str,
    source: &'a str,
    tokens: &'a [Token],
    cursor: usize,
    depth: usize,
}

impl Parser<'_> {
    fn token(&self, ahead: usize) -> Token {
        self.tokens[(self.cursor + ahead).min(self.tokens.len() - 1)]
    }

    fn peek(&self) -> &str {
        self.peek_n(0)
    }

    fn peek_n(&self, ahead: usize) -> &str {
        let span = self.token(ahead).span;
        &self.source[span.start..span.end]
    }

    fn at(&self, spelling: &str) -> bool {
        self.peek() == spelling
    }

    fn eat(&mut self, spelling: &str) -> bool {
        if self.eof() || !self.at(spelling) {
            return false;
        }
        self.cursor += 1;
        true
    }

    fn expect(&mut self, spelling: &str) -> ParseResult<()> {
        if self.eat(spelling) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{spelling}` {}", self.found())))
        }
    }

    fn found(&self) -> String {
        if self.eof() {
            "at end of file".into()
        } else {
            format!("before `{}`", self.peek())
        }
    }

    fn identifier(&mut self) -> ParseResult<String> {
        self.take(Self::at_identifier, "an identifier")
    }

    fn string(&mut self) -> ParseResult<String> {
        self.take(Self::at_string, "a quoted string")
    }

    fn number(&mut self) -> ParseResult<String> {
        self.take(Self::at_number, "a number")
    }

    fn take(&mut self, matches: fn(&Self) -> bool, name: &str) -> ParseResult<String> {
        if !matches(self) {
            return Err(self.error(format!("expected {name} {}", self.found())));
        }
        let value = self.peek().to_owned();
        self.cursor += 1;
        Ok(value)
    }

    fn at_identifier(&self) -> bool {
        self.token(0).kind == Kind::Identifier
    }

    fn at_string(&self) -> bool {
        self.token(0).kind == Kind::String
    }

    fn at_number(&self) -> bool {
        matches!(self.token(0).kind, Kind::Integer | Kind::Real)
    }

    fn at_real(&self) -> bool {
        self.token(0).kind == Kind::Real
    }

    fn eof(&self) -> bool {
        self.token(0).kind == Kind::Eof
    }

    fn offset(&self) -> usize {
        self.token(0).span.start
    }

    fn end(&self) -> usize {
        self.cursor
            .checked_sub(1)
            .map_or(0, |index| self.tokens[index].span.end)
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        Diagnostic {
            resource: self.resource.into(),
            span: self.token(0).span,
            code: "syntax",
            message: message.into(),
        }
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> ParseResult<T>) -> ParseResult<T> {
        const MAX_DEPTH: usize = 128;
        if self.depth == MAX_DEPTH {
            return Err(self.error("Modelica nesting exceeds the parser limit of 128"));
        }
        self.depth += 1;
        let parsed = parse(self);
        self.depth -= 1;
        parsed
    }
}
