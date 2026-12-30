use super::*;

impl Parser {
    pub(super) fn program(&mut self) -> ParseResult<Program> {
        let start = self.current().span.start;
        self.expect(TokenKind::Algorithm, "expected 'algoritmo'")?;
        let name = self.expect(TokenKind::Identifier, "expected algorithm name")?;
        self.expect(TokenKind::Semicolon, "expected ';' after algorithm name")?;
        let globals = if self.matches(TokenKind::Variables) {
            self.variable_block()?
        } else {
            Vec::new()
        };
        let main = self.block(true)?;
        let mut functions = Vec::new();
        while self.matches(TokenKind::Function) {
            functions.push(self.function()?);
        }
        let end = self
            .expect(TokenKind::EndOfFile, "expected end of file")?
            .span
            .end;
        Ok(Program {
            name: name.lexeme,
            name_span: name.span,
            globals,
            main,
            functions,
            span: SourceSpan { start, end },
        })
    }

    fn variable_block(&mut self) -> ParseResult<Vec<VariableDecl>> {
        let mut declarations = Vec::new();
        while !self.check(TokenKind::EndVariables) && !self.check(TokenKind::EndOfFile) {
            declarations.push(self.variable_declaration(true)?);
        }
        if declarations.is_empty() {
            return Err(self.error("expected a variable after 'variáveis'"));
        }
        self.expect(TokenKind::EndVariables, "expected 'fim-variáveis'")?;
        Ok(declarations)
    }

    fn variable_declaration(&mut self, semicolon: bool) -> ParseResult<VariableDecl> {
        let start = self.current().span.start;
        let mut names = vec![self.identifier()?];
        while self.matches(TokenKind::Comma) {
            names.push(self.identifier()?);
        }
        self.expect(TokenKind::Colon, "expected ':' after variable name")?;
        let (data_type, dimensions) = self.type_specifier()?;
        let end = if semicolon {
            self.expect(TokenKind::Semicolon, "expected ';' after declaration")?
                .span
                .end
        } else {
            self.previous().span.end
        };
        Ok(VariableDecl {
            names,
            data_type,
            dimensions,
            span: SourceSpan { start, end },
        })
    }

    fn type_specifier(&mut self) -> ParseResult<(DataType, Vec<usize>)> {
        if self.matches(TokenKind::Matrix) {
            let mut dimensions = Vec::new();
            while self.matches(TokenKind::LeftBracket) {
                let size = self.expect(TokenKind::IntegerLiteral, "expected matrix dimension")?;
                dimensions.push(parse_integer(&size)? as usize);
                self.expect(
                    TokenKind::RightBracket,
                    "expected ']' after matrix dimension",
                )?;
            }
            if dimensions.is_empty() {
                return Err(self.error("expected at least one matrix dimension"));
            }
            self.expect(TokenKind::From, "expected 'de' before matrix element type")?;
            let data_type = self.plural_type()?;
            Ok((data_type, dimensions))
        } else {
            Ok((self.primitive_type()?, Vec::new()))
        }
    }

    fn primitive_type(&mut self) -> ParseResult<DataType> {
        let token = self.advance();
        match token.kind {
            TokenKind::Integer => Ok(DataType::Integer),
            TokenKind::Real => Ok(DataType::Real),
            TokenKind::Character => Ok(DataType::Character),
            TokenKind::Literal => Ok(DataType::Literal),
            TokenKind::Logical => Ok(DataType::Logical),
            _ => Err(Diagnostic::new(
                DiagnosticKind::Syntax,
                "expected a primitive type",
                token.span,
            )),
        }
    }

    fn plural_type(&mut self) -> ParseResult<DataType> {
        let token = self.advance();
        match token.kind {
            TokenKind::Integers => Ok(DataType::Integer),
            TokenKind::Reals => Ok(DataType::Real),
            TokenKind::Characters => Ok(DataType::Character),
            TokenKind::Literals => Ok(DataType::Literal),
            TokenKind::Logicals => Ok(DataType::Logical),
            _ => Err(Diagnostic::new(
                DiagnosticKind::Syntax,
                "expected a plural primitive type for matrix elements",
                token.span,
            )),
        }
    }

    fn function(&mut self) -> ParseResult<FunctionDecl> {
        let start = self.previous().span.start;
        let name = self.identifier()?;
        self.expect(TokenKind::LeftParen, "expected '(' after function name")?;
        let mut parameters = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                let parameter = self.identifier()?;
                let start = parameter.span.start;
                self.expect(TokenKind::Colon, "expected ':' after parameter name")?;
                let (data_type, dimensions) = self.type_specifier()?;
                parameters.push(VariableDecl {
                    names: vec![parameter],
                    data_type,
                    dimensions,
                    span: SourceSpan {
                        start,
                        end: self.previous().span.end,
                    },
                });
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RightParen, "expected ')' after parameters")?;
        let return_type = if self.matches(TokenKind::Colon) {
            Some(self.primitive_type()?)
        } else {
            None
        };
        let mut locals = Vec::new();
        while self.check(TokenKind::Identifier) {
            locals.push(self.variable_declaration(true)?);
        }
        let body = self.block(false)?;
        Ok(FunctionDecl {
            name: name.name,
            name_span: name.span,
            parameters,
            locals,
            return_type,
            span: SourceSpan {
                start,
                end: body.span.end,
            },
            body,
        })
    }
}
