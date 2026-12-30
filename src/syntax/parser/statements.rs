use super::*;

impl Parser {
    pub(super) fn block(&mut self, allow_debug_close: bool) -> ParseResult<Block> {
        let start = self
            .expect(TokenKind::Start, "expected 'início'")?
            .span
            .start;
        let mut statements = Vec::new();
        while !self.check(TokenKind::End) && !self.check(TokenKind::EndOfFile) {
            statements.push(self.statement()?);
        }
        let end = self
            .expect_debug_close(
                TokenKind::End,
                "fim",
                "expected 'fim' to close block",
                allow_debug_close,
            )?
            .span
            .end;
        Ok(Block {
            statements,
            span: SourceSpan { start, end },
        })
    }

    fn statement(&mut self) -> ParseResult<Statement> {
        match self.current().kind {
            TokenKind::If => self.if_statement(),
            TokenKind::While => self.while_statement(),
            TokenKind::Repeat => self.repeat_statement(),
            TokenKind::For => self.for_statement(),
            TokenKind::Return => self.return_statement(),
            TokenKind::Identifier if self.peek(1).kind == TokenKind::LeftParen => {
                let call = self.call_expression()?;
                let end = self
                    .expect(TokenKind::Semicolon, "expected ';' after function call")?
                    .span
                    .end;
                let span = SourceSpan {
                    start: call.span.start,
                    end,
                };
                Ok(Statement::Call { call, span })
            }
            TokenKind::Identifier => self.assignment_statement(),
            _ => Err(self.error("expected a statement")),
        }
    }

    fn assignment_statement(&mut self) -> ParseResult<Statement> {
        let target = self.lvalue()?;
        self.expect(
            TokenKind::Assign,
            &format!("expected '{}' in assignment", crate::ASSIGNMENT_OPERATOR),
        )?;
        let value = self.expression(0)?;
        let end = self
            .expect(TokenKind::Semicolon, "expected ';' after assignment")?
            .span
            .end;
        Ok(Statement::Assign {
            span: SourceSpan {
                start: target.span.start,
                end,
            },
            target,
            value,
        })
    }

    fn return_statement(&mut self) -> ParseResult<Statement> {
        let start = self.advance().span.start;
        let value = if self.check(TokenKind::Semicolon) {
            None
        } else {
            Some(self.expression(0)?)
        };
        let end = self
            .expect(TokenKind::Semicolon, "expected ';' after return")?
            .span
            .end;
        Ok(Statement::Return {
            value,
            span: SourceSpan { start, end },
        })
    }

    fn if_statement(&mut self) -> ParseResult<Statement> {
        let start = self.advance().span.start;
        let condition = self.expression(0)?;
        self.expect(TokenKind::Then, "expected 'então' after condition")?;
        let then_branch = Box::new(self.statement_sequence(&[TokenKind::Else, TokenKind::EndIf])?);
        let else_branch = if self.matches(TokenKind::Else) {
            Some(Box::new(self.statement_sequence(&[TokenKind::EndIf])?))
        } else {
            None
        };
        let end = self
            .expect_debug_close(TokenKind::EndIf, "fim-se", "expected 'fim-se'", true)?
            .span
            .end;
        Ok(Statement::If {
            condition,
            then_branch,
            else_branch,
            span: SourceSpan { start, end },
        })
    }

    fn while_statement(&mut self) -> ParseResult<Statement> {
        let start = self.advance().span.start;
        let condition = self.expression(0)?;
        self.expect(TokenKind::Do, "expected 'faça' after condition")?;
        let body = Box::new(self.statement_sequence(&[TokenKind::EndWhile])?);
        let end = self
            .expect(TokenKind::EndWhile, "expected 'fim-enquanto'")?
            .span
            .end;
        Ok(Statement::While {
            condition,
            body,
            span: SourceSpan { start, end },
        })
    }

    fn repeat_statement(&mut self) -> ParseResult<Statement> {
        let start = self.advance().span.start;
        let body = Box::new(self.statement_sequence(&[TokenKind::To])?);
        self.expect(TokenKind::To, "expected 'até' after repeat body")?;
        let condition = self.expression(0)?;
        let end = self
            .expect(TokenKind::Semicolon, "expected ';' after repeat condition")?
            .span
            .end;
        Ok(Statement::Repeat {
            body,
            condition,
            span: SourceSpan { start, end },
        })
    }

    fn for_statement(&mut self) -> ParseResult<Statement> {
        let start = self.advance().span.start;
        let target = self.lvalue()?;
        self.expect(TokenKind::From, "expected 'de' in for loop")?;
        let from = self.expression(0)?;
        self.expect(TokenKind::To, "expected 'até' in for loop")?;
        let to = self.expression(0)?;
        let step = if self.matches(TokenKind::Step) {
            let sign = if self.matches(TokenKind::Minus) {
                -1
            } else {
                self.matches(TokenKind::Plus);
                1
            };
            let value = self.expect(TokenKind::IntegerLiteral, "expected integer step")?;
            sign * parse_integer(&value)?
        } else {
            1
        };
        self.expect(TokenKind::Do, "expected 'faça' in for loop")?;
        let body = Box::new(self.statement_sequence(&[TokenKind::EndFor])?);
        let end = self
            .expect(TokenKind::EndFor, "expected 'fim-para'")?
            .span
            .end;
        Ok(Statement::For {
            target,
            start: from,
            end: to,
            step,
            body,
            span: SourceSpan { start, end },
        })
    }

    fn statement_sequence(&mut self, terminators: &[TokenKind]) -> ParseResult<Statement> {
        let start = self.current().span.start;
        let mut statements = Vec::new();
        while !terminators.contains(&self.current().kind) && !self.check(TokenKind::EndOfFile) {
            statements.push(self.with_nesting(Self::statement)?);
        }
        let end = statements
            .last()
            .map_or(start, |statement| statement.span().end);
        Ok(Statement::Sequence {
            statements,
            span: SourceSpan { start, end },
        })
    }
}
