//! Lexer for tokenizing DaC source code

use crate::ast::Span;
use crate::error::LexerError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    // Sections
    NodesSection,       // #nodes
    ConnectionsSection, // #connections

    // Delimiters
    LParen,   // (
    RParen,   // )
    LBrace,   // {
    RBrace,   // }
    LBracket, // [
    RBracket, // ]

    // Operators
    Arrow,     // >
    LeftArrow, // <
    BiArrow,   // <>
    Colon,     // :
    Dot,       // .

    // Values
    Identifier(String),
    String(String),
    Number(String),

    // Whitespace
    Newline,

    // End of file
    Eof,
}

pub struct Lexer {
    input: Vec<char>,
    source: String,
    filename: String,
    pos: usize,
    line: u32,
    column: u32,
    byte_offset: usize,
}

impl Lexer {
    pub fn new(filename: String, source: String) -> Self {
        Self {
            input: source.chars().collect(),
            source,
            filename,
            pos: 0,
            line: 1,
            column: 1,
            byte_offset: 0,
        }
    }

    fn named_source(&self) -> miette::NamedSource<String> {
        miette::NamedSource::new(&self.filename, self.source.clone())
    }

    pub fn tokenize(&mut self) -> Result<Vec<(Token, Span)>, LexerError> {
        let mut tokens = Vec::new();

        loop {
            self.skip_whitespace_and_comments()?;

            if self.is_eof() {
                tokens.push((Token::Eof, self.current_span()));
                break;
            }

            tokens.push(self.next_token()?);
        }

        Ok(tokens)
    }

    fn next_token(&mut self) -> Result<(Token, Span), LexerError> {
        let start_offset = self.byte_offset;
        let start_line = self.line;
        let start_column = self.column;
        let c = self.current_char();

        let token = match c {
            '\n' => {
                self.advance();
                Token::Newline
            }
            '(' => {
                self.advance();
                Token::LParen
            }
            ')' => {
                self.advance();
                Token::RParen
            }
            '{' => {
                self.advance();
                Token::LBrace
            }
            '}' => {
                self.advance();
                Token::RBrace
            }
            '[' => {
                self.advance();
                Token::LBracket
            }
            ']' => {
                self.advance();
                Token::RBracket
            }
            ':' => {
                self.advance();
                Token::Colon
            }
            '.' => {
                self.advance();
                Token::Dot
            }
            '<' => {
                self.advance();
                if !self.is_eof() && self.current_char() == '>' {
                    self.advance();
                    Token::BiArrow
                } else {
                    Token::LeftArrow
                }
            }
            '>' => {
                self.advance();
                Token::Arrow
            }
            '"' | '\'' => self.read_string(c)?,
            '#' => self.read_section()?,
            _ if c.is_ascii_digit() => self.read_number()?,
            _ if c.is_alphabetic() || c == '_' => self.read_identifier()?,
            _ => {
                let length = c.len_utf8();
                return Err(LexerError::UnexpectedCharacter {
                    character: c,
                    line: start_line,
                    column: start_column,
                    span: miette::SourceSpan::new(start_offset.into(), length),
                    source_code: self.named_source(),
                });
            }
        };

        let end_offset = self.byte_offset;
        let length = end_offset - start_offset;
        let span = Span::new(start_line, start_column, start_offset, length);

        Ok((token, span))
    }

    fn read_section(&mut self) -> Result<Token, LexerError> {
        let start_offset = self.byte_offset;
        let span = self.current_span();
        self.advance(); // Skip '#'

        let ident = self.read_identifier_str();

        match ident.as_str() {
            "nodes" => Ok(Token::NodesSection),
            "connections" => Ok(Token::ConnectionsSection),
            _ => Err(LexerError::UnknownSection {
                section: ident,
                line: span.line,
                column: span.column,
                span: miette::SourceSpan::new(start_offset.into(), self.byte_offset - start_offset),
                source_code: self.named_source(),
            }),
        }
    }

    fn read_identifier(&mut self) -> Result<Token, LexerError> {
        let ident = self.read_identifier_str();
        Ok(Token::Identifier(ident))
    }

    fn read_identifier_str(&mut self) -> String {
        let mut ident = String::new();

        while !self.is_eof() {
            let c = self.current_char();
            if c.is_alphanumeric() || c == '_' {
                ident.push(c);
                self.advance();
            } else {
                break;
            }
        }

        ident
    }

    fn read_string(&mut self, quote: char) -> Result<Token, LexerError> {
        let start_offset = self.byte_offset;
        let start_span = self.current_span();
        self.advance(); // Skip opening quote
        let mut s = String::new();

        while !self.is_eof() {
            let c = self.current_char();

            if c == quote {
                self.advance(); // Skip closing quote
                return Ok(Token::String(s));
            }

            if c == '\\' {
                self.advance();
                if self.is_eof() {
                    return Err(LexerError::UnterminatedString {
                        line: start_span.line,
                        column: start_span.column,
                        span: miette::SourceSpan::new(
                            start_offset.into(),
                            self.byte_offset - start_offset,
                        ),
                        source_code: self.named_source(),
                    });
                }
                let escaped = self.current_char();
                match escaped {
                    'n' => s.push('\n'),
                    't' => s.push('\t'),
                    'r' => s.push('\r'),
                    '\\' => s.push('\\'),
                    '"' => s.push('"'),
                    '\'' => s.push('\''),
                    _ => {
                        s.push('\\');
                        s.push(escaped);
                    }
                }
                self.advance();
            } else {
                s.push(c);
                self.advance();
            }
        }

        Err(LexerError::UnterminatedString {
            line: start_span.line,
            column: start_span.column,
            span: miette::SourceSpan::new(start_offset.into(), self.byte_offset - start_offset),
            source_code: self.named_source(),
        })
    }

    fn read_number(&mut self) -> Result<Token, LexerError> {
        let mut num = String::new();

        while !self.is_eof() {
            let c = self.current_char();
            if c.is_ascii_digit() || c == '.' {
                num.push(c);
                self.advance();
            } else {
                break;
            }
        }

        Ok(Token::Number(num))
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), LexerError> {
        loop {
            if self.is_eof() {
                break;
            }

            let c = self.current_char();

            // Skip whitespace (except newlines)
            if c == ' ' || c == '\t' || c == '\r' {
                self.advance();
                continue;
            }

            // Check for comments
            if c == '/' && self.peek() == Some('/') {
                // Single-line comment
                while !self.is_eof() && self.current_char() != '\n' {
                    self.advance();
                }
                continue;
            }

            if c == '/' && self.peek() == Some('*') {
                // Multi-line comment
                self.advance(); // Skip '/'
                self.advance(); // Skip '*'

                while !self.is_eof() {
                    if self.current_char() == '*' && self.peek() == Some('/') {
                        self.advance(); // Skip '*'
                        self.advance(); // Skip '/'
                        break;
                    }
                    self.advance();
                }
                continue;
            }

            break;
        }

        Ok(())
    }

    fn current_char(&self) -> char {
        self.input[self.pos]
    }

    fn peek(&self) -> Option<char> {
        if self.pos + 1 < self.input.len() {
            Some(self.input[self.pos + 1])
        } else {
            None
        }
    }

    fn advance(&mut self) {
        if !self.is_eof() {
            let c = self.current_char();
            // Track byte offset (UTF-8 byte length)
            self.byte_offset += c.len_utf8();

            if c == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
            self.pos += 1;
        }
    }

    fn current_span(&self) -> Span {
        Span::new(self.line, self.column, self.byte_offset, 0)
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenize_simple(input: &str) -> Vec<Token> {
        let mut lexer = Lexer::new("test.qk".to_string(), input.to_string());
        lexer
            .tokenize()
            .unwrap()
            .into_iter()
            .map(|(token, _)| token)
            .collect()
    }

    #[test]
    fn test_section_headers() {
        let tokens = tokenize_simple("#nodes\n#connections");
        assert_eq!(
            tokens,
            vec![
                Token::NodesSection,
                Token::Newline,
                Token::ConnectionsSection,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_delimiters() {
        let tokens = tokenize_simple("( ) { } [ ]");
        assert_eq!(
            tokens,
            vec![
                Token::LParen,
                Token::RParen,
                Token::LBrace,
                Token::RBrace,
                Token::LBracket,
                Token::RBracket,
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_connection_operators() {
        let tokens = tokenize_simple("> < <>");
        assert_eq!(
            tokens,
            vec![Token::Arrow, Token::LeftArrow, Token::BiArrow, Token::Eof]
        );
    }

    #[test]
    fn test_identifiers() {
        let tokens = tokenize_simple("Node_A someProperty func123");
        assert_eq!(
            tokens,
            vec![
                Token::Identifier("Node_A".to_string()),
                Token::Identifier("someProperty".to_string()),
                Token::Identifier("func123".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_string_literals() {
        let tokens = tokenize_simple(r#""hello world" 'single quoted'"#);
        assert_eq!(
            tokens,
            vec![
                Token::String("hello world".to_string()),
                Token::String("single quoted".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_string_escapes() {
        let tokens = tokenize_simple(r#""line1\nline2\ttab""#);
        assert_eq!(
            tokens,
            vec![Token::String("line1\nline2\ttab".to_string()), Token::Eof]
        );
    }

    #[test]
    fn test_numbers() {
        let tokens = tokenize_simple("42 3.14 100");
        assert_eq!(
            tokens,
            vec![
                Token::Number("42".to_string()),
                Token::Number("3.14".to_string()),
                Token::Number("100".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_single_line_comment() {
        let tokens = tokenize_simple("Node_A // this is a comment\nNode_B");
        assert_eq!(
            tokens,
            vec![
                Token::Identifier("Node_A".to_string()),
                Token::Newline,
                Token::Identifier("Node_B".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_multi_line_comment() {
        let tokens = tokenize_simple("Node_A /* multi\nline\ncomment */ Node_B");
        assert_eq!(
            tokens,
            vec![
                Token::Identifier("Node_A".to_string()),
                Token::Identifier("Node_B".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_dot_operator() {
        let tokens = tokenize_simple("Parent.Child");
        assert_eq!(
            tokens,
            vec![
                Token::Identifier("Parent".to_string()),
                Token::Dot,
                Token::Identifier("Child".to_string()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn test_invalid_character() {
        let mut lexer = Lexer::new("test.qk".to_string(), "Node_A - Node_B".to_string());
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(matches!(
            err,
            LexerError::UnexpectedCharacter { character: '-', .. }
        ));
    }

    #[test]
    fn test_unterminated_string() {
        let mut lexer = Lexer::new("test.qk".to_string(), r#""unterminated"#.to_string());
        let result = lexer.tokenize();
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            LexerError::UnterminatedString { .. }
        ));
    }

    #[test]
    fn test_unknown_section() {
        let mut lexer = Lexer::new("test.qk".to_string(), "#invalid".to_string());
        let result = lexer.tokenize();
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(
            matches!(err, LexerError::UnknownSection { ref section, .. } if section == "invalid")
        );
    }

    #[test]
    fn test_position_tracking() {
        let mut lexer = Lexer::new("test.qk".to_string(), "Node_A\n  Node_B".to_string());
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].1.line, 1); // Node_A on line 1
        assert_eq!(tokens[1].1.line, 1); // Newline on line 1
        assert_eq!(tokens[2].1.line, 2); // Node_B on line 2
    }
}
