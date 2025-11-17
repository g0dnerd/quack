//! Error types for the Quack parser

use miette::Diagnostic;
use thiserror::Error;

/// Main error type for all parsing operations
#[derive(Error, Debug, Diagnostic)]
pub enum QuackError {
    #[error(transparent)]
    #[diagnostic(transparent)]
    Lexer(#[from] LexerError),

    #[error(transparent)]
    #[diagnostic(transparent)]
    Parser(#[from] ParserError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Errors that occur during lexical analysis
#[derive(Error, Debug, Diagnostic)]
pub enum LexerError {
    #[error("Unexpected character '{character}' at line {line}, column {column}")]
    #[diagnostic(
        code(quack::lexer::unexpected_char),
        help("Only alphanumeric characters, underscores, and specific operators are allowed")
    )]
    UnexpectedCharacter {
        character: char,
        line: u32,
        column: u32,
        #[label("here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Unterminated string literal at line {line}, column {column}")]
    #[diagnostic(
        code(quack::lexer::unterminated_string),
        help("Add a closing quote to terminate the string")
    )]
    UnterminatedString {
        line: u32,
        column: u32,
        #[label("string starts here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Unknown section '#{section}' at line {line}, column {column}")]
    #[diagnostic(
        code(quack::lexer::unknown_section),
        help("Valid sections are: #nodes, #connections")
    )]
    UnknownSection {
        section: String,
        line: u32,
        column: u32,
        #[label("unknown section")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },
}

/// Errors that occur during parsing
#[derive(Error, Debug, Diagnostic)]
pub enum ParserError {
    #[error("Document must start with #nodes section")]
    #[diagnostic(
        code(quack::parser::missing_nodes_section),
        help("Every Quack document must begin with '#nodes'")
    )]
    MissingNodesSection {
        #[label("expected #nodes here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Duplicate node name '{name}'")]
    #[diagnostic(
        code(quack::parser::duplicate_node),
        help("Each node name must be unique within its scope")
    )]
    DuplicateNodeName {
        name: String,
        #[label("duplicate node declared here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Node declarations must be separated by newlines")]
    #[diagnostic(
        code(quack::parser::missing_newline),
        help("Node names cannot contain whitespace. Each node must be on its own line")
    )]
    MissingNewlineBetweenNodes {
        #[label("unexpected token here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Expected closing delimiter '{expected}'")]
    #[diagnostic(
        code(quack::parser::unmatched_delimiter),
        help("Make sure all opening delimiters have matching closing delimiters")
    )]
    UnmatchedDelimiter {
        expected: String,
        #[label("expected '{expected}' here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Connection references undefined node '{node}'")]
    #[diagnostic(
        code(quack::parser::undefined_node),
        help("Make sure all nodes referenced in connections are defined in the #nodes section")
    )]
    UndefinedNode {
        node: String,
        #[label("undefined node referenced here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Connection cannot be to child node '{node}'")]
    #[diagnostic(
        code(quack::parser::connection_to_child),
        help("Connections can only be made to top-level nodes, not nested child nodes")
    )]
    ConnectionToChildNode {
        node: String,
        #[label("child node reference here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Property '{name}' should not have parentheses")]
    #[diagnostic(
        code(quack::parser::property_with_parens),
        help("Properties are declared without parentheses. Only functions use ()")
    )]
    PropertyWithParentheses {
        name: String,
        #[label("remove these parentheses")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Function '{name}' must have parentheses")]
    #[diagnostic(
        code(quack::parser::function_without_parens),
        help("Functions must be declared with parentheses, e.g., 'functionName()'")
    )]
    FunctionWithoutParentheses {
        name: String,
        #[label("add () here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Unknown body element type '{element_type}'")]
    #[diagnostic(
        code(quack::parser::unknown_element_type),
        help("Valid types are: property/prop/p or function/func/f")
    )]
    UnknownBodyElementType {
        element_type: String,
        #[label("unknown type")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Expected {expected}, found {found}")]
    #[diagnostic(code(quack::parser::unexpected_token))]
    UnexpectedToken {
        expected: String,
        found: String,
        #[label("unexpected token")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Expected value (string, number, or identifier)")]
    #[diagnostic(
        code(quack::parser::expected_value),
        help(
            "Configuration values can be strings (\"text\"), numbers (42), or identifiers (blue)"
        )
    )]
    ExpectedValue {
        #[label("expected value here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Expected identifier")]
    #[diagnostic(code(quack::parser::expected_identifier))]
    ExpectedIdentifier {
        #[label("expected identifier here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },

    #[error("Expected connection operator (>, <, or <>)")]
    #[diagnostic(
        code(quack::parser::expected_connection_op),
        help("Valid connection operators: > (directed), < (reverse), <> (bidirectional)")
    )]
    ExpectedConnectionOperator {
        #[label("expected operator here")]
        span: miette::SourceSpan,
        #[source_code]
        source_code: miette::NamedSource<String>,
    },
}
