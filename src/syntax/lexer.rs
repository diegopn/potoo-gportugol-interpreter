use crate::source::{Diagnostic, DiagnosticKind, SourceLocation, SourceSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Identifier,
    IntegerLiteral,
    RealLiteral,
    CharacterLiteral,
    StringLiteral,
    Algorithm,
    Variables,
    EndVariables,
    Integer,
    Real,
    Character,
    Literal,
    Logical,
    Start,
    End,
    True,
    False,
    Or,
    And,
    Not,
    If,
    Else,
    Then,
    EndIf,
    While,
    Do,
    EndWhile,
    For,
    From,
    To,
    Step,
    EndFor,
    Matrix,
    Integers,
    Reals,
    Characters,
    Literals,
    Logicals,
    Function,
    Return,
    Repeat,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Pipe,
    Caret,
    Ampersand,
    Tilde,
    Assign,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    LogicalOr,
    LogicalAnd,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Colon,
    Semicolon,
    EndOfFile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub span: SourceSpan,
}

macro_rules! keywords {
    ($($word:literal => $kind:ident),+ $(,)?) => {
        const KEYWORDS: &[(&str, TokenKind)] = &[$(($word, TokenKind::$kind)),+];
        /// Words recognized as keywords by the lexer.
        pub const LANGUAGE_KEYWORDS: &[&str] = &[$($word),+];
    };
}

keywords! {
    "fim-variáveis" => EndVariables,
    "fim-enquanto" => EndWhile,
    "fim-para" => EndFor,
    "fim-se" => EndIf,
    "algoritmo" => Algorithm,
    "variáveis" => Variables,
    "inteiro" => Integer,
    "caractere" => Character,
    "literal" => Literal,
    "lógico" => Logical,
    "verdadeiro" => True,
    "falso" => False,
    "início" => Start,
    "fim" => End,
    "ou" => Or,
    "e" => And,
    "não" => Not,
    "se" => If,
    "senão" => Else,
    "então" => Then,
    "enquanto" => While,
    "faça" => Do,
    "para" => For,
    "de" => From,
    "até" => To,
    "passo" => Step,
    "matriz" => Matrix,
    "inteiros" => Integers,
    "reais" => Reals,
    "caracteres" => Characters,
    "literais" => Literals,
    "lógicos" => Logicals,
    "real" => Real,
    "função" => Function,
    "retorne" => Return,
    "repita" => Repeat,
}

pub(crate) fn unclosed_block_comment(source: &str) -> Option<SourceSpan> {
    if !source.contains("/*") {
        return None;
    }
    let mut lexer = Lexer::new(source, false);
    let _ = lexer.run();
    lexer.unclosed_comment
}

pub(crate) fn lex_for_highlight(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<Token>> {
    let mut lexer = Lexer::new(source, true);
    lexer.regions = Some(crate::editor::EditorRegions::new(cancelled));
    let tokens = match lexer.run() {
        Ok(tokens) => tokens,
        Err(_) => std::mem::take(&mut lexer.tokens),
    };
    (!cancelled()).then_some(tokens)
}

pub(crate) fn editor_regions(
    source: &str,
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<crate::SourceRegion>> {
    let mut lexer = Lexer::new(source, true);
    lexer.regions = Some(crate::editor::EditorRegions::new(cancelled));
    let _ = lexer.run();
    lexer.regions?.finish(source)
}

pub(crate) fn first_token_kind(source: &str) -> Option<TokenKind> {
    let mut lexer = Lexer::new(source, true);
    lexer.first_token_only = true;
    lexer.run().ok()?.into_iter().next().map(|token| token.kind)
}

pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Lexer::new(source, false).run()
}

pub(crate) fn lex_for_arguments(source: &str) -> Vec<Token> {
    let mut lexer = Lexer::new(source, true);
    match lexer.run() {
        Ok(tokens) => tokens,
        Err(_) => lexer.tokens,
    }
}

pub(crate) fn lex_editor(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Lexer::new(source, true).run()
}

struct Lexer<'a> {
    source: &'a str,
    offset: usize,
    line: usize,
    column: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
    unclosed_comment: Option<SourceSpan>,
    editor: bool,
    first_token_only: bool,
    regions: Option<crate::editor::EditorRegions<'a>>,
}

impl<'a> Lexer<'a> {
    fn new(source: &'a str, editor: bool) -> Self {
        Self {
            source,
            offset: usize::from(source.starts_with('\u{feff}')) * '\u{feff}'.len_utf8(),
            line: 1,
            column: 1,
            tokens: Vec::new(),
            diagnostics: Vec::new(),
            unclosed_comment: None,
            editor,
            first_token_only: false,
            regions: None,
        }
    }

    fn cancelled(&self) -> bool {
        self.regions
            .as_ref()
            .is_some_and(|regions| regions.cancelled())
    }

    fn record_region(&mut self, start: usize, literal: bool, closed: bool) {
        if let Some(regions) = &mut self.regions {
            regions.record(start, self.offset, literal, closed);
        }
    }

    fn run(&mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while let Some(character) = self.current() {
            if self.cancelled() || (self.first_token_only && !self.tokens.is_empty()) {
                break;
            }
            if matches!(character, ' ' | '\t') {
                self.skip_horizontal_whitespace();
                continue;
            }
            // Recovery masks use nonbreaking spaces to preserve UTF-8 offsets.
            if self.editor && character == '\u{00a0}' {
                self.advance();
                continue;
            }
            if matches!(character, '\n' | '\r') {
                self.advance();
                continue;
            }

            if self.remaining().starts_with("//") {
                let start = self.offset;
                self.advance();
                self.advance();
                while !self.cancelled()
                    && self.current().is_some_and(|value| {
                        value != '\n' && !(value == '\r' && self.peek(1) == Some('\n'))
                    })
                {
                    self.advance();
                }
                self.record_region(start, false, false);
                continue;
            }

            if self.remaining().starts_with("/*") {
                let start = self.offset;
                self.block_comment();
                self.record_region(start, false, self.unclosed_comment.is_none());
                continue;
            }

            if self.keyword() {
                continue;
            }

            let start = self.location();
            if character == '_' || character.is_alphabetic() {
                self.identifier(start);
                continue;
            }
            if character.is_ascii_digit() {
                self.number(start);
                continue;
            }
            if character == '"' || character == '\'' {
                let closed = self.quoted_literal(start, character);
                self.record_region(start.byte_offset, true, closed);
                continue;
            }

            self.operator_or_error(start, character);
        }

        let location = self.location();
        self.tokens.push(Token {
            kind: TokenKind::EndOfFile,
            lexeme: String::new(),
            span: SourceSpan {
                start: location,
                end: location,
            },
        });

        if self.diagnostics.is_empty() {
            Ok(std::mem::take(&mut self.tokens))
        } else {
            Err(std::mem::take(&mut self.diagnostics))
        }
    }

    fn skip_horizontal_whitespace(&mut self) {
        let skipped = self
            .source
            .as_bytes()
            .get(self.offset..)
            .expect("lexer offset must be within the source")
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t'))
            .count();
        self.offset += skipped;
        self.column += skipped;
    }

    fn current(&self) -> Option<char> {
        self.remaining().chars().next()
    }

    fn peek(&self, offset: usize) -> Option<char> {
        self.remaining().chars().nth(offset)
    }

    fn remaining(&self) -> &'a str {
        &self.source[self.offset..]
    }

    fn location(&self) -> SourceLocation {
        SourceLocation {
            line: self.line,
            column: self.column,
            byte_offset: self.offset,
        }
    }

    fn advance(&mut self) -> Option<char> {
        let character = self.current()?;
        if character == '\r' {
            self.offset += 1;
            if self.source.as_bytes().get(self.offset) == Some(&b'\n') {
                self.offset += 1;
            }
            self.line += 1;
            self.column = 1;
            return Some('\n');
        }
        self.offset += character.len_utf8();
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(character)
    }

    fn span_from(&self, start: SourceLocation) -> SourceSpan {
        SourceSpan {
            start,
            end: self.location(),
        }
    }

    fn emit(&mut self, start: SourceLocation, kind: TokenKind) {
        let span = self.span_from(start);
        self.tokens.push(Token {
            kind,
            lexeme: self.source[span.start.byte_offset..span.end.byte_offset].to_owned(),
            span,
        });
    }

    fn error(&mut self, start: SourceLocation, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::new(
            DiagnosticKind::Lexical,
            message,
            self.span_from(start),
        ));
    }

    fn keyword(&mut self) -> bool {
        for (keyword, kind) in KEYWORDS {
            if !self.remaining().starts_with(keyword) {
                continue;
            }
            let after = &self.remaining()[keyword.len()..];
            if after.chars().next().is_some_and(is_identifier_continue) {
                continue;
            }
            let start = self.location();
            for _ in keyword.chars() {
                self.advance();
            }
            self.emit(start, *kind);
            return true;
        }
        false
    }

    fn identifier(&mut self, start: SourceLocation) {
        while self.current().is_some_and(is_identifier_continue) && !self.cancelled() {
            self.advance();
        }
        let span = self.span_from(start);
        let lexeme = &self.source[span.start.byte_offset..span.end.byte_offset];
        if !lexeme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            self.diagnostics.push(Diagnostic::new(
                DiagnosticKind::Lexical,
                "identifiers must contain only ASCII letters, digits, and underscores",
                span,
            ));
            return;
        }
        self.tokens.push(Token {
            kind: TokenKind::Identifier,
            lexeme: lexeme.to_owned(),
            span,
        });
    }

    fn number(&mut self, start: SourceLocation) {
        if self.current() == Some('0') {
            if let Some(prefix) = self
                .peek(1)
                .filter(|prefix| matches!(*prefix, 'b' | 'B' | 'c' | 'C' | 'x' | 'X'))
            {
                self.advance();
                self.advance();
                let base = match prefix.to_ascii_lowercase() {
                    'b' => 2,
                    'c' => 8,
                    _ => 16,
                };
                let digits_start = self.offset;
                while self
                    .current()
                    .is_some_and(|value| value.is_ascii_alphanumeric())
                {
                    self.advance();
                }
                let digits = &self.source[digits_start..self.offset];
                let valid = !digits.is_empty()
                    && digits.chars().all(|digit| match base {
                        2 => matches!(digit, '0' | '1'),
                        8 => matches!(digit, '0'..='7'),
                        _ => digit.is_ascii_hexdigit(),
                    });
                if valid {
                    self.emit(start, TokenKind::IntegerLiteral);
                } else {
                    self.error(start, "invalid integer literal for its base");
                }
                return;
            }
        }

        while self.current().is_some_and(|value| value.is_ascii_digit()) {
            self.advance();
        }
        let mut kind = TokenKind::IntegerLiteral;
        if self.current() == Some('.') && self.peek(1).is_some_and(|value| value.is_ascii_digit()) {
            kind = TokenKind::RealLiteral;
            self.advance();
            while self.current().is_some_and(|value| value.is_ascii_digit()) {
                self.advance();
            }
        }
        self.emit(start, kind);
    }

    fn quoted_literal(&mut self, start: SourceLocation, quote: char) -> bool {
        self.advance();
        let content_start = self.offset;
        let mut closed = false;
        let mut unsupported_character = false;
        while let Some(character) = self.current() {
            if self.cancelled() {
                return false;
            }
            if character == quote {
                let content_end = self.offset;
                self.advance();
                closed = true;
                if unsupported_character {
                    self.error(
                        start,
                        "literal characters must be in the reference range U+0003..U+00FF",
                    );
                } else if quote == '\''
                    && character_count(&self.source[content_start..content_end]) > 1
                {
                    self.error(
                        start,
                        "a character literal must contain at most one character",
                    );
                } else {
                    self.emit(
                        start,
                        if quote == '\'' {
                            TokenKind::CharacterLiteral
                        } else {
                            TokenKind::StringLiteral
                        },
                    );
                }
                break;
            }
            if quote == '"' && matches!(character, '\n' | '\r') {
                break;
            }
            unsupported_character |= !(3..=0xFF).contains(&u32::from(character));
            if character == '\\' {
                self.advance();
                unsupported_character |= self
                    .current()
                    .is_some_and(|value| !(3..=0xFF).contains(&u32::from(value)));
                if self
                    .current()
                    .is_none_or(|value| matches!(value, '\n' | '\r'))
                {
                    break;
                }
            }
            self.advance();
        }
        if !closed {
            self.error(
                start,
                if quote == '\'' {
                    "unterminated character literal"
                } else {
                    "unterminated string literal"
                },
            );
        }
        closed
    }

    fn block_comment(&mut self) {
        let start = self.location();
        self.advance();
        self.advance();
        while !self.is_at_end() && !self.cancelled() {
            if self.remaining().starts_with("*/") {
                self.advance();
                self.advance();
                return;
            }
            self.advance();
        }
        let span = SourceSpan {
            start,
            end: self.location(),
        };
        self.unclosed_comment = Some(span);
        self.diagnostics.push(Diagnostic::new(
            DiagnosticKind::Lexical,
            "unterminated block comment",
            span,
        ));
    }

    fn operator_or_error(&mut self, start: SourceLocation, character: char) {
        self.advance();
        let kind = match character {
            '+' => Some(TokenKind::Plus),
            '-' => Some(TokenKind::Minus),
            '*' => Some(TokenKind::Star),
            '/' => Some(TokenKind::Slash),
            '%' => Some(TokenKind::Percent),
            '^' => Some(TokenKind::Caret),
            '~' => Some(TokenKind::Tilde),
            '(' => Some(TokenKind::LeftParen),
            ')' => Some(TokenKind::RightParen),
            '[' => Some(TokenKind::LeftBracket),
            ']' => Some(TokenKind::RightBracket),
            ',' => Some(TokenKind::Comma),
            ';' => Some(TokenKind::Semicolon),
            ':' if self.consume_if('=') => Some(TokenKind::Assign),
            ':' => Some(TokenKind::Colon),
            '=' => Some(TokenKind::Equal),
            '<' if self.consume_if('=') => Some(TokenKind::LessEqual),
            '<' if self.consume_if('>') => Some(TokenKind::NotEqual),
            '<' => Some(TokenKind::Less),
            '>' if self.consume_if('=') => Some(TokenKind::GreaterEqual),
            '>' => Some(TokenKind::Greater),
            '|' if self.consume_if('|') => {
                self.error(start, "symbolic logical operators are not supported");
                return;
            }
            '|' => Some(TokenKind::Pipe),
            '&' if self.consume_if('&') => {
                self.error(start, "symbolic logical operators are not supported");
                return;
            }
            '&' => Some(TokenKind::Ampersand),
            _ => None,
        };
        if let Some(kind) = kind {
            self.emit(start, kind);
        } else {
            self.error(start, format!("unexpected character '{character}'"));
        }
    }

    fn consume_if(&mut self, expected: char) -> bool {
        if self.current() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn is_at_end(&self) -> bool {
        self.offset >= self.source.len()
    }
}

fn is_identifier_continue(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn character_count(literal: &str) -> usize {
    let mut count = 0;
    let mut escaped = false;
    for character in literal.chars() {
        if escaped {
            count += 1;
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else {
            count += 1;
        }
    }
    count
}
