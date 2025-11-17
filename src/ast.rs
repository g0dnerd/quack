//! Abstract Syntax Tree definitions

use std::fmt;

/// Position information for error reporting
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: u32,
    pub column: u32,
    pub byte_offset: usize,
    pub length: usize,
}

impl Span {
    pub fn new(line: u32, column: u32, byte_offset: usize, length: usize) -> Self {
        Self {
            line,
            column,
            byte_offset,
            length,
        }
    }

    /// Convert to a miette::SourceSpan for error reporting
    pub fn to_source_span(&self) -> miette::SourceSpan {
        miette::SourceSpan::new(self.byte_offset.into(), self.length)
    }
}

/// Complete document AST
#[derive(Debug, PartialEq, Eq)]
pub struct Document {
    pub nodes: NodesSection,
    pub connections: Option<ConnectionsSection>,
}

/// #nodes section
#[derive(Debug, PartialEq, Eq)]
pub struct NodesSection {
    pub nodes: Vec<NodeDeclaration>,
}

/// #connections section
#[derive(Debug, PartialEq, Eq)]
pub struct ConnectionsSection {
    pub connections: Vec<Connection>,
}

/// Node declaration: NodeName (config) [children] {body}
#[derive(Debug, PartialEq, Eq)]
pub struct NodeDeclaration {
    pub name: String,
    pub span: Span,
    pub config: Option<Vec<ConfigEntry>>,
    pub children: Option<Vec<NodeDeclaration>>,
    pub body: Option<Vec<BodyElement>>,
}

/// Body element types (properties and functions)
#[derive(Debug, PartialEq, Eq)]
pub enum BodyElement {
    Property { name: String },
    Function { name: String },
}

/// Connection between nodes
#[derive(Debug, PartialEq, Eq)]
pub struct Connection {
    pub from: NodeRef,
    pub to: NodeRef,
    pub kind: ConnectionKind,
    pub span: Span,
    pub config: Option<Vec<ConfigEntry>>,
}

/// Connection direction/type
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ConnectionKind {
    Directed,      // >
    Reverse,       // <
    Bidirectional, // <>
}

impl fmt::Display for ConnectionKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ConnectionKind::Directed => write!(f, ">"),
            ConnectionKind::Reverse => write!(f, "<"),
            ConnectionKind::Bidirectional => write!(f, "<>"),
        }
    }
}

/// Node reference (supports dotted paths like Parent.Child)
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct NodeRef {
    pub path: Vec<String>,
}

impl NodeRef {
    pub fn new(name: String) -> Self {
        Self { path: vec![name] }
    }

    pub fn from_path(path: Vec<String>) -> Self {
        Self { path }
    }

    pub fn full_path(&self) -> String {
        self.path.join(".")
    }
}

/// Configuration entry: [key]: value
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigEntry {
    pub key: String,
    pub value: ConfigValue,
}

/// Value types for configuration
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ConfigValue {
    String(String),
    Identifier(String),
    Number(String), // Store as string to preserve precision
}
