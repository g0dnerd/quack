//! Parser for building AST from tokens

use crate::{ast::*, error::ParserError, lexer::Token};
use std::collections::{HashMap, HashSet};

type Result<T> = std::result::Result<T, Box<ParserError>>;

pub struct Parser {
    tokens: Vec<(Token, Span)>,
    pos: usize,
    filename: String,
    source: String,
}

impl Parser {
    pub fn new(filename: String, source: String, tokens: Vec<(Token, Span)>) -> Self {
        Self {
            tokens,
            pos: 0,
            filename,
            source,
        }
    }

    fn named_source(&self) -> miette::NamedSource<String> {
        miette::NamedSource::new(&self.filename, self.source.clone())
    }

    pub fn parse(&mut self) -> Result<Document> {
        self.skip_newlines();

        // Document must start with #nodes
        if !self.check(&Token::NodesSection) {
            let span = self.current_span();
            return Err(Box::new(ParserError::MissingNodesSection {
                span: span.to_source_span(),
                source_code: self.named_source(),
            }));
        }

        let nodes = self.parse_nodes_section()?;

        self.skip_newlines();

        let connections = if self.check(&Token::ConnectionsSection) {
            Some(self.parse_connections_section()?)
        } else {
            None
        };

        self.expect(&Token::Eof)?;

        // Validation: check for undefined node references in connections
        if let Some(ref conns) = connections {
            let node_names = self.collect_node_names(&nodes.nodes);
            self.validate_connections(conns, &node_names)?;
        }

        Ok(Document { nodes, connections })
    }

    fn parse_nodes_section(&mut self) -> Result<NodesSection> {
        self.expect(&Token::NodesSection)?;
        self.skip_newlines();

        let mut nodes = Vec::new();
        let mut seen_names = HashSet::new();

        while !self.is_eof() && !self.check(&Token::ConnectionsSection) {
            if self.check(&Token::Newline) {
                self.advance();
                continue;
            }

            let node = self.parse_node_declaration(&mut seen_names)?;

            // Ensure node declarations are separated by newlines
            if !self.check(&Token::Newline)
                && !self.check(&Token::ConnectionsSection)
                && !self.is_eof()
            {
                let span = self.current_span();
                return Err(Box::new(ParserError::MissingNewlineBetweenNodes {
                    span: span.to_source_span(),
                    source_code: self.named_source(),
                }));
            }

            nodes.push(node);
            self.skip_newlines();
        }

        Ok(NodesSection { nodes })
    }

    fn parse_node_declaration(
        &mut self,
        seen_names: &mut HashSet<String>,
    ) -> Result<NodeDeclaration> {
        let (name, span) = self.expect_identifier()?;

        // Check for duplicate names
        if seen_names.contains(&name) {
            return Err(Box::new(ParserError::DuplicateNodeName {
                name: name.clone(),
                span: span.to_source_span(),
                source_code: self.named_source(),
            }));
        }
        seen_names.insert(name.clone());

        // Parse components in strict order: (config) [children] {body}
        let config = if self.check(&Token::LParen) {
            Some(self.parse_config()?)
        } else {
            None
        };

        let children = if self.check(&Token::LBracket) {
            Some(self.parse_children()?)
        } else {
            None
        };

        let body = if self.check(&Token::LBrace) {
            Some(self.parse_body()?)
        } else {
            None
        };

        Ok(NodeDeclaration {
            name,
            span,
            config,
            children,
            body,
        })
    }

    fn parse_config(&mut self) -> Result<Vec<ConfigEntry>> {
        self.expect(&Token::LParen)?;
        self.skip_newlines();

        let mut entries = Vec::new();

        while !self.check(&Token::RParen) {
            if self.check(&Token::Newline) {
                self.advance();
                continue;
            }

            entries.push(self.parse_config_entry()?);
            self.skip_newlines();
        }

        self.expect(&Token::RParen)?;
        Ok(entries)
    }

    fn parse_config_entry(&mut self) -> Result<ConfigEntry> {
        self.expect(&Token::LBracket)?;
        let (key, _) = self.expect_identifier()?;
        self.expect(&Token::RBracket)?;
        self.expect(&Token::Colon)?;

        let value = self.parse_value()?;

        Ok(ConfigEntry { key, value })
    }

    fn parse_value(&mut self) -> Result<ConfigValue> {
        match self.current() {
            Token::String(s) => {
                let s = s.clone();
                self.advance();
                Ok(ConfigValue::String(s))
            }
            Token::Number(n) => {
                let n = n.clone();
                self.advance();
                Ok(ConfigValue::Number(n))
            }
            Token::Identifier(id) => {
                let id = id.clone();
                self.advance();
                Ok(ConfigValue::Identifier(id))
            }
            _ => {
                let span = self.current_span();
                Err(Box::new(ParserError::ExpectedValue {
                    span: span.to_source_span(),
                    source_code: self.named_source(),
                }))
            }
        }
    }

    fn parse_children(&mut self) -> Result<Vec<NodeDeclaration>> {
        self.expect(&Token::LBracket)?;
        self.skip_newlines();

        let mut children = Vec::new();
        let mut seen_names = HashSet::new();

        while !self.check(&Token::RBracket) {
            if self.check(&Token::Newline) {
                self.advance();
                continue;
            }

            children.push(self.parse_node_declaration(&mut seen_names)?);
            self.skip_newlines();
        }

        self.expect(&Token::RBracket)?;
        Ok(children)
    }

    fn parse_body(&mut self) -> Result<Vec<BodyElement>> {
        self.expect(&Token::LBrace)?;
        self.skip_newlines();

        let mut elements = Vec::new();

        while !self.check(&Token::RBrace) {
            if self.check(&Token::Newline) {
                self.advance();
                continue;
            }

            elements.push(self.parse_body_element()?);
            self.skip_newlines();
        }

        self.expect(&Token::RBrace)?;
        Ok(elements)
    }

    fn parse_body_element(&mut self) -> Result<BodyElement> {
        self.expect(&Token::LBracket)?;

        // Parse element type: property|prop|p or function|func|f
        let (elem_type, _) = self.expect_identifier()?;

        self.expect(&Token::RBracket)?;

        let (name, _) = self.expect_identifier()?;

        // Check if it's a function (has parentheses)
        let is_function = if self.check(&Token::LParen) {
            self.advance();
            self.expect(&Token::RParen)?;
            true
        } else {
            false
        };

        match elem_type.as_str() {
            "property" | "prop" | "p" => {
                if is_function {
                    let span = self.current_span();
                    return Err(Box::new(ParserError::PropertyWithParentheses {
                        name,
                        span: span.to_source_span(),
                        source_code: self.named_source(),
                    }));
                }
                Ok(BodyElement::Property { name })
            }
            "function" | "func" | "f" => {
                if !is_function {
                    let span = self.current_span();
                    return Err(Box::new(ParserError::FunctionWithoutParentheses {
                        name,
                        span: span.to_source_span(),
                        source_code: self.named_source(),
                    }));
                }
                Ok(BodyElement::Function { name })
            }
            _ => {
                let span = self.current_span();
                Err(Box::new(ParserError::UnknownBodyElementType {
                    element_type: elem_type,
                    span: span.to_source_span(),
                    source_code: self.named_source(),
                }))
            }
        }
    }

    fn parse_connections_section(&mut self) -> Result<ConnectionsSection> {
        self.expect(&Token::ConnectionsSection)?;
        self.skip_newlines();

        let mut connections = Vec::new();

        while !self.is_eof() {
            if self.check(&Token::Newline) {
                self.advance();
                continue;
            }

            if self.check(&Token::Eof) {
                break;
            }

            connections.push(self.parse_connection()?);
            self.skip_newlines();
        }

        Ok(ConnectionsSection { connections })
    }

    fn parse_connection(&mut self) -> Result<Connection> {
        let from = self.parse_node_ref()?;
        let span = self.current_span();

        // Parse connection operator
        let kind = if self.check(&Token::Arrow) {
            self.advance();
            ConnectionKind::Directed
        } else if self.check(&Token::LeftArrow) {
            self.advance();
            ConnectionKind::Reverse
        } else if self.check(&Token::BiArrow) {
            self.advance();
            ConnectionKind::Bidirectional
        } else {
            return Err(Box::new(ParserError::ExpectedConnectionOperator {
                span: span.to_source_span(),
                source_code: self.named_source(),
            }));
        };

        let to = self.parse_node_ref()?;

        let config = if self.check(&Token::LParen) {
            Some(self.parse_config()?)
        } else {
            None
        };

        Ok(Connection {
            from,
            to,
            kind,
            span,
            config,
        })
    }

    fn parse_node_ref(&mut self) -> Result<NodeRef> {
        let mut path = Vec::new();
        let (name, _) = self.expect_identifier()?;
        path.push(name);

        // Parse dotted path (e.g., Parent.Child)
        while self.check(&Token::Dot) {
            self.advance();
            let (segment, _) = self.expect_identifier()?;
            path.push(segment);
        }

        Ok(NodeRef::from_path(path))
    }

    // Validation helpers

    fn collect_node_names(&self, nodes: &[NodeDeclaration]) -> HashMap<String, Vec<String>> {
        let mut names = HashMap::new();

        fn collect_recursive(
            nodes: &[NodeDeclaration],
            prefix: Option<&str>,
            names: &mut HashMap<String, Vec<String>>,
        ) {
            for node in nodes {
                let full_name = if let Some(p) = prefix {
                    format!("{}.{}", p, node.name)
                } else {
                    node.name.clone()
                };

                let mut parts = vec![node.name.clone()];
                if let Some(p) = prefix {
                    let mut prefix_parts: Vec<String> =
                        p.split('.').map(|s| s.to_string()).collect();
                    prefix_parts.push(node.name.clone());
                    parts = prefix_parts;
                }

                names.insert(full_name.clone(), parts);

                if let Some(ref children) = node.children {
                    collect_recursive(children, Some(&full_name), names);
                }
            }
        }

        collect_recursive(nodes, None, &mut names);
        names
    }

    fn validate_connections(
        &self,
        connections: &ConnectionsSection,
        node_names: &HashMap<String, Vec<String>>,
    ) -> Result<()> {
        for conn in &connections.connections {
            let from_path = conn.from.full_path();
            let to_path = conn.to.full_path();

            if !node_names.contains_key(&from_path) {
                return Err(Box::new(ParserError::UndefinedNode {
                    node: from_path,
                    span: conn.span.to_source_span(),
                    source_code: self.named_source(),
                }));
            }

            if !node_names.contains_key(&to_path) {
                return Err(Box::new(ParserError::UndefinedNode {
                    node: to_path.clone(),
                    span: conn.span.to_source_span(),
                    source_code: self.named_source(),
                }));
            }

            // Check if connection tries to connect a parent to one of its child nodes.
            // A child node has more than one component in its path
            if conn.to.path.len() > 1 && conn.to.path.contains(&conn.from.full_path()) {
                return Err(Box::new(ParserError::ConnectionToChildNode {
                    node: to_path,
                    span: conn.span.to_source_span(),
                    source_code: self.named_source(),
                }));
            }
        }

        Ok(())
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos].0
    }

    fn current_span(&self) -> Span {
        self.tokens[self.pos].1
    }

    fn check(&self, token: &Token) -> bool {
        if self.pos >= self.tokens.len() {
            return false;
        }
        std::mem::discriminant(self.current()) == std::mem::discriminant(token)
    }

    fn advance(&mut self) -> (Token, Span) {
        if !self.is_eof() {
            self.pos += 1;
        }
        self.tokens[self.pos - 1].clone()
    }

    fn expect(&mut self, expected: &Token) -> Result<()> {
        if self.check(expected) {
            self.advance();
            Ok(())
        } else {
            let span = self.current_span();
            let expected_str = format!("{:?}", expected);
            let found_str = format!("{:?}", self.current());
            Err(Box::new(ParserError::UnexpectedToken {
                expected: expected_str,
                found: found_str,
                span: span.to_source_span(),
                source_code: self.named_source(),
            }))
        }
    }

    fn expect_identifier(&mut self) -> Result<(String, Span)> {
        let span = self.current_span();
        match self.current() {
            Token::Identifier(name) => {
                let name = name.clone();
                self.advance();
                Ok((name, span))
            }
            _ => Err(Box::new(ParserError::ExpectedIdentifier {
                span: span.to_source_span(),
                source_code: self.named_source(),
            })),
        }
    }

    fn skip_newlines(&mut self) {
        while self.check(&Token::Newline) {
            self.advance();
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.tokens.len() || matches!(self.current(), Token::Eof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    fn parse(input: &str) -> std::result::Result<Document, String> {
        let filename = "test.qk".to_string();
        let source = input.to_string();
        let mut lexer = Lexer::new(filename.clone(), source.clone());
        let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
        let mut parser = Parser::new(filename, source, tokens);
        parser.parse().map_err(|e| e.to_string())
    }

    // === Valid Document Tests ===

    #[test]
    fn test_simple_node() {
        let input = "#nodes\nNode_A";
        let doc = parse(input).unwrap();
        assert_eq!(doc.nodes.nodes.len(), 1);
        assert_eq!(doc.nodes.nodes[0].name, "Node_A");
    }

    #[test]
    fn test_node_with_config() {
        let input = r#"#nodes
Node_A (
  [color]: green
  [shape]: rectangle
)"#;
        let doc = parse(input).unwrap();
        let node = &doc.nodes.nodes[0];
        assert_eq!(node.name, "Node_A");
        let config = node.config.as_ref().unwrap();
        assert_eq!(config.len(), 2);
        assert_eq!(config[0].key, "color");
        assert_eq!(config[1].key, "shape");
    }

    #[test]
    fn test_node_with_children() {
        let input = r#"#nodes
Parent [
  Child_A
  Child_B
]"#;
        let doc = parse(input).unwrap();
        let parent = &doc.nodes.nodes[0];
        assert_eq!(parent.name, "Parent");
        let children = parent.children.as_ref().unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].name, "Child_A");
        assert_eq!(children[1].name, "Child_B");
    }

    #[test]
    fn test_node_with_body() {
        let input = r#"#nodes
Node_A {
  [property] name
  [function] doSomething()
}"#;
        let doc = parse(input).unwrap();
        let node = &doc.nodes.nodes[0];
        let body = node.body.as_ref().unwrap();
        assert_eq!(body.len(), 2);
        assert!(matches!(&body[0], BodyElement::Property { name } if name == "name"));
        assert!(matches!(&body[1], BodyElement::Function { name } if name == "doSomething"));
    }

    #[test]
    fn test_node_with_all_components() {
        let input = r#"#nodes
Service (
  [color]: blue
) [
  Database
] {
  [prop] connectionString
  [func] connect()
}"#;
        let doc = parse(input).unwrap();
        let node = &doc.nodes.nodes[0];
        assert_eq!(node.name, "Service");
        assert!(node.config.is_some());
        assert!(node.children.is_some());
        assert!(node.body.is_some());
    }

    #[test]
    fn test_nested_children() {
        let input = r#"#nodes
Level1 [
  Level2 [
    Level3
  ]
]"#;
        let doc = parse(input).unwrap();
        let level1 = &doc.nodes.nodes[0];
        let level2 = &level1.children.as_ref().unwrap()[0];
        let level3 = &level2.children.as_ref().unwrap()[0];
        assert_eq!(level3.name, "Level3");
    }

    #[test]
    fn test_simple_connection() {
        let input = r#"#nodes
Node_A
Node_B

#connections
Node_A > Node_B"#;
        let doc = parse(input).unwrap();
        let conn = &doc.connections.as_ref().unwrap().connections[0];
        assert_eq!(conn.from.full_path(), "Node_A");
        assert_eq!(conn.to.full_path(), "Node_B");
        assert_eq!(conn.kind, ConnectionKind::Directed);
    }

    #[test]
    fn test_connection_with_config() {
        let input = r#"#nodes
Node_A
Node_B

#connections
Node_A > Node_B (
  [kind]: inheritance
  [text]: "connects to"
)"#;
        let doc = parse(input).unwrap();
        let conn = &doc.connections.as_ref().unwrap().connections[0];
        let config = conn.config.as_ref().unwrap();
        assert_eq!(config.len(), 2);
        assert_eq!(config[0].key, "kind");
        assert!(matches!(&config[1].value, ConfigValue::String(s) if s == "connects to"));
    }

    #[test]
    fn test_bidirectional_connection() {
        let input = r#"#nodes
Node_A
Node_B

#connections
Node_A <> Node_B"#;
        let doc = parse(input).unwrap();
        let conn = &doc.connections.as_ref().unwrap().connections[0];
        assert_eq!(conn.kind, ConnectionKind::Bidirectional);
    }

    #[test]
    fn test_reverse_connection() {
        let input = r#"#nodes
Node_A
Node_B

#connections
Node_A < Node_B"#;
        let doc = parse(input).unwrap();
        let conn = &doc.connections.as_ref().unwrap().connections[0];
        assert_eq!(conn.kind, ConnectionKind::Reverse);
    }

    #[test]
    fn test_multiple_nodes_and_connections() {
        let input = r#"#nodes
Node_A
Node_B
Node_C

#connections
Node_A > Node_B
Node_B > Node_C"#;
        let doc = parse(input).unwrap();
        assert_eq!(doc.nodes.nodes.len(), 3);
        assert_eq!(doc.connections.as_ref().unwrap().connections.len(), 2);
    }

    #[test]
    fn test_body_element_aliases() {
        let input = r#"#nodes
Node_A {
  [prop] propertyA
  [p] propertyB
  [func] functionA()
  [f] functionB()
}"#;
        let doc = parse(input).unwrap();
        let body = doc.nodes.nodes[0].body.as_ref().unwrap();
        assert_eq!(body.len(), 4);
    }

    #[test]
    fn test_comments_ignored() {
        let input = r#"#nodes
// This is a comment
Node_A /* inline comment */ (
  [color]: blue // another comment
)
/* Multi-line
   comment */
Node_B"#;
        let doc = parse(input).unwrap();
        assert_eq!(doc.nodes.nodes.len(), 2);
    }

    #[test]
    fn test_string_values_in_config() {
        let input = r#"#nodes
Node_A (
  [label]: "My Node"
  [tooltip]: 'Single quoted'
)"#;
        let doc = parse(input).unwrap();
        let config = doc.nodes.nodes[0].config.as_ref().unwrap();
        assert!(matches!(&config[0].value, ConfigValue::String(s) if s == "My Node"));
        assert!(matches!(&config[1].value, ConfigValue::String(s) if s == "Single quoted"));
    }

    #[test]
    fn test_number_values_in_config() {
        let input = r#"#nodes
Node_A (
  [width]: 100
  [height]: 3.14
)"#;
        let doc = parse(input).unwrap();
        let config = doc.nodes.nodes[0].config.as_ref().unwrap();
        assert!(matches!(&config[0].value, ConfigValue::Number(n) if n == "100"));
        assert!(matches!(&config[1].value, ConfigValue::Number(n) if n == "3.14"));
    }

    // === Invalid Document Tests ===

    #[test]
    fn test_missing_nodes_section() {
        let input = "#connections\nNode_A > Node_B";
        let result = parse(input);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("must start with #nodes"));
    }

    #[test]
    fn test_duplicate_node_names() {
        let input = r#"#nodes
Node_A
Node_A"#;
        let result = parse(input);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Duplicate node name"));
    }

    #[test]
    fn test_node_name_with_whitespace() {
        let input = r#"#nodes
Node A (
  [color]: green
)"#;
        let result = parse(input);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .contains("must be separated by newlines")
        );
    }

    #[test]
    fn test_missing_closing_bracket() {
        let input = r#"#nodes
Parent [
  Child

#connections"#;
        let result = parse(input);
        assert!(result.is_err());
        // Should fail when trying to parse #connections as a node name or missing ]
    }

    #[test]
    fn test_undefined_node_in_connection() {
        let input = r#"#nodes
Node_A

#connections
Node_A > Node_B"#;
        let result = parse(input);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("undefined node"));
        assert!(err.contains("Node_B"));
    }

    #[test]
    fn test_connection_to_child_node() {
        let input = r#"#nodes
Parent [
  Child
]

#connections
Parent > Parent.Child"#;
        let result = parse(input);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("child node") || err.contains("Child"));
    }

    #[test]
    fn test_property_with_parentheses() {
        let input = r#"#nodes
Node_A {
  [property] badProp()
}"#;
        let result = parse(input);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("should not have parentheses"));
    }

    #[test]
    fn test_function_without_parentheses() {
        let input = r#"#nodes
Node_A {
  [function] badFunc
}"#;
        let result = parse(input);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("must have parentheses"));
    }

    #[test]
    fn test_invalid_body_element_type() {
        let input = r#"#nodes
Node_A {
  [invalid] something
}"#;
        let result = parse(input);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Unknown body element type"));
    }

    #[test]
    fn test_unmatched_delimiters() {
        let input = r#"#nodes
Node_A (
  [color]: blue
}  "#;
        let result = parse(input);
        assert!(result.is_err());
        // Should fail due to mismatched delimiters
        let err = result.unwrap_err();
        assert!(err.contains("Expected") || err.contains("found"));
    }

    #[test]
    fn test_dotted_node_reference() {
        let input = r#"#nodes
Parent [
  Child
]

#connections
Parent > Parent.Child"#;
        let result = parse(input);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("child node") || err.contains("Child"));
    }
}
