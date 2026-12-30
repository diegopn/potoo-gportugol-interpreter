use crate::{
    ExecutionOptions,
    ast::{
        BinaryOp, Block, Expr, ExprKind, FunctionDecl, Identifier, LValue, Literal, Program,
        Statement, UnaryOp, VariableDecl,
    },
    lexer::{Token, TokenKind, lex},
    source::{DataType, Diagnostic, DiagnosticKind, SourceSpan},
};

type ParseResult<T> = Result<T, Diagnostic>;

mod declarations;
mod expressions;
mod statements;

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    parse_with_options(source, ExecutionOptions::default())
}

pub fn parse_with_options(
    source: &str,
    options: ExecutionOptions,
) -> Result<Program, Vec<Diagnostic>> {
    let tokens = lex(source)?;
    parse_tokens_with_options(tokens, options)
}

pub(crate) fn parse_tokens_with_options(
    tokens: Vec<Token>,
    options: ExecutionOptions,
) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(tokens, options)
        .program()
        .map_err(|diagnostic| vec![diagnostic])
}

struct Parser {
    tokens: Vec<Token>,
    current: usize,
    options: ExecutionOptions,
    nesting: usize,
    debug_closers: Option<Vec<&'static str>>,
}

impl Parser {
    fn new(tokens: Vec<Token>, options: ExecutionOptions) -> Self {
        Self {
            tokens,
            current: 0,
            options,
            nesting: 0,
            debug_closers: None,
        }
    }

    fn with_nesting<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> ParseResult<T>,
    ) -> ParseResult<T> {
        self.nesting += 1;
        if self.nesting > self.options.max_parse_depth.clamp(1, 64) {
            self.nesting -= 1;
            return Err(self.error("parser nesting limit exceeded"));
        }
        let result = parse(self);
        self.nesting -= 1;
        result
    }

    fn identifier(&mut self) -> ParseResult<Identifier> {
        let token = self.expect(TokenKind::Identifier, "expected identifier")?;
        Ok(Identifier {
            name: token.lexeme,
            span: token.span,
        })
    }

    fn current(&self) -> &Token {
        &self.tokens[self.current]
    }

    fn previous(&self) -> &Token {
        &self.tokens[self.current - 1]
    }

    fn peek(&self, distance: usize) -> &Token {
        self.tokens
            .get(self.current + distance)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits EOF"))
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if token.kind != TokenKind::EndOfFile {
            self.current += 1;
        }
        token
    }

    fn check(&self, kind: TokenKind) -> bool {
        self.current().kind == kind
    }

    fn matches(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_debug_close(
        &mut self,
        kind: TokenKind,
        spelling: &'static str,
        message: &str,
        allow: bool,
    ) -> ParseResult<Token> {
        if allow
            && self.check(TokenKind::EndOfFile)
            && let Some(closers) = &mut self.debug_closers
        {
            closers.push(spelling);
            return Ok(self.current().clone());
        }
        self.expect(kind, message)
    }

    fn expect(&mut self, kind: TokenKind, message: &str) -> ParseResult<Token> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            Err(self.error(message))
        }
    }

    fn error(&self, message: &str) -> Diagnostic {
        let location = self.current().span.start;
        Diagnostic::new(
            DiagnosticKind::Syntax,
            message,
            SourceSpan {
                start: location,
                end: self.current().span.end,
            },
        )
    }
}

fn binary_operator(kind: TokenKind) -> Option<(u8, BinaryOp)> {
    Some(match kind {
        TokenKind::Or | TokenKind::LogicalOr => (1, BinaryOp::Or),
        TokenKind::And | TokenKind::LogicalAnd => (2, BinaryOp::And),
        TokenKind::Pipe => (3, BinaryOp::BitwiseOr),
        TokenKind::Caret => (4, BinaryOp::BitwiseXor),
        TokenKind::Ampersand => (5, BinaryOp::BitwiseAnd),
        TokenKind::Equal => (6, BinaryOp::Equal),
        TokenKind::NotEqual => (6, BinaryOp::NotEqual),
        TokenKind::Less => (7, BinaryOp::Less),
        TokenKind::LessEqual => (7, BinaryOp::LessEqual),
        TokenKind::Greater => (7, BinaryOp::Greater),
        TokenKind::GreaterEqual => (7, BinaryOp::GreaterEqual),
        TokenKind::Plus => (8, BinaryOp::Add),
        TokenKind::Minus => (8, BinaryOp::Subtract),
        TokenKind::Star => (9, BinaryOp::Multiply),
        TokenKind::Slash => (9, BinaryOp::Divide),
        TokenKind::Percent => (9, BinaryOp::Remainder),
        _ => return None,
    })
}

fn parse_integer(token: &Token) -> ParseResult<i64> {
    let text = token.lexeme.as_str();
    let value = if text.len() > 2 && text.starts_with('0') {
        match text.as_bytes()[1].to_ascii_lowercase() {
            b'b' => i64::from_str_radix(&text[2..], 2).map(|value| i64::from(value as i32)),
            b'c' => i64::from_str_radix(&text[2..], 8).map(|value| i64::from(value as i32)),
            b'x' => i64::from_str_radix(&text[2..], 16).map(|value| i64::from(value as i32)),
            _ => text.parse(),
        }
    } else {
        text.parse()
    };
    value.map_err(|_| {
        Diagnostic::new(
            DiagnosticKind::Syntax,
            "integer literal is out of range",
            token.span,
        )
    })
}

fn parse_character(token: &Token) -> ParseResult<char> {
    let decoded = decode_quoted(&token.lexeme, '\'');
    let mut chars = decoded.chars();
    Ok(chars.next().unwrap_or('\0'))
}

fn decode_quoted(text: &str, quote: char) -> String {
    let inner = text
        .strip_prefix(quote)
        .and_then(|s| s.strip_suffix(quote))
        .unwrap_or("");
    let mut result = String::new();
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        let Some(escaped) = chars.next() else { break };
        result.push(match escaped {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '0',
            '\\' => '\\',
            '"' => '"',
            '\'' => '\'',
            other => other,
        });
    }
    result
}

pub(crate) fn complete_debug_prefix(source: &str) -> Option<String> {
    let mut parser = Parser::new(lex(source).ok()?, ExecutionOptions::default());
    parser.debug_closers = Some(Vec::new());
    parser.program().ok()?;
    let closers = parser.debug_closers?;
    let completed = if closers.is_empty() {
        source.to_owned()
    } else {
        format!("{source}\n{}", closers.join("\n"))
    };
    parse(&completed).ok()?;
    Some(completed)
}
