use super::*;

// Bound recursive AST destruction and handling of nested expressions.
const MAX_EXPRESSION_DEPTH: usize = 128;

fn expression_depth_exceeds(root: &Expr, limit: usize) -> bool {
    let mut pending = vec![(root, 1)];
    while let Some((expression, depth)) = pending.pop() {
        if depth > limit {
            return true;
        }
        match &expression.kind {
            ExprKind::Literal(_) => {}
            ExprKind::Variable(value) => {
                pending.extend(value.indexes.iter().map(|index| (index, depth + 1)))
            }
            ExprKind::Call { args, .. } => {
                pending.extend(args.iter().map(|argument| (argument, depth + 1)))
            }
            ExprKind::Unary { value, .. } => pending.push((value, depth + 1)),
            ExprKind::Binary { left, right, .. } => {
                pending.push((left, depth + 1));
                pending.push((right, depth + 1));
            }
        }
    }
    false
}

impl Parser {
    fn checked_expression(&self, expression: Expr) -> ParseResult<Expr> {
        let limit = self.options.max_parse_depth.clamp(1, MAX_EXPRESSION_DEPTH);
        if expression_depth_exceeds(&expression, limit) {
            Err(Diagnostic::new(
                DiagnosticKind::Syntax,
                "expression nesting limit exceeded",
                expression.span,
            ))
        } else {
            Ok(expression)
        }
    }

    pub(super) fn lvalue(&mut self) -> ParseResult<LValue> {
        let name = self.identifier()?;
        let mut indexes = Vec::new();
        while self.matches(TokenKind::LeftBracket) {
            indexes.push(self.with_nesting(|parser| parser.expression(0))?);
            self.expect(TokenKind::RightBracket, "expected ']' after index")?;
        }
        let end = self.previous().span.end;
        Ok(LValue {
            name: name.name,
            name_span: name.span,
            indexes,
            span: SourceSpan {
                start: name.span.start,
                end,
            },
        })
    }

    pub(super) fn call_expression(&mut self) -> ParseResult<Expr> {
        self.with_nesting(Self::call_expression_inner)
    }

    fn call_expression_inner(&mut self) -> ParseResult<Expr> {
        let name = self.identifier()?;
        self.expect(TokenKind::LeftParen, "expected '(' after function name")?;
        let mut args = Vec::new();
        if !self.check(TokenKind::RightParen) {
            loop {
                args.push(self.expression(0)?);
                if !self.matches(TokenKind::Comma) {
                    break;
                }
            }
        }
        let end = self
            .expect(TokenKind::RightParen, "expected ')' after arguments")?
            .span
            .end;
        Ok(Expr {
            kind: ExprKind::Call {
                name: name.name,
                name_span: name.span,
                args,
            },
            span: SourceSpan {
                start: name.span.start,
                end,
            },
        })
    }

    pub(super) fn expression(&mut self, min_precedence: u8) -> ParseResult<Expr> {
        let mut left = self.unary()?;
        while let Some((precedence, operator)) = binary_operator(self.current().kind) {
            if precedence < min_precedence {
                break;
            }
            self.advance();
            if matches!(self.current().kind, TokenKind::Plus | TokenKind::Minus) {
                return Err(self.error("use parênteses ao aplicar sinal após um operador binário, por exemplo 3 + (-2)"));
            }
            let right = self.expression(precedence + 1)?;
            left = self.checked_expression(Expr {
                span: SourceSpan {
                    start: left.span.start,
                    end: right.span.end,
                },
                kind: ExprKind::Binary {
                    left: Box::new(left),
                    op: operator,
                    right: Box::new(right),
                },
            })?;
        }
        self.checked_expression(left)
    }

    fn unary(&mut self) -> ParseResult<Expr> {
        let operator = match self.current().kind {
            TokenKind::Plus => Some(UnaryOp::Positive),
            TokenKind::Minus => Some(UnaryOp::Negative),
            TokenKind::Not => Some(UnaryOp::Not),
            TokenKind::Tilde => Some(UnaryOp::BitwiseNot),
            _ => None,
        };
        if let Some(op) = operator {
            let start = self.advance().span.start;
            let value = self.primary()?;
            return Ok(Expr {
                span: SourceSpan {
                    start,
                    end: value.span.end,
                },
                kind: ExprKind::Unary {
                    op,
                    value: Box::new(value),
                },
            });
        }
        self.primary()
    }

    fn primary(&mut self) -> ParseResult<Expr> {
        if self.matches(TokenKind::LeftParen) {
            let start = self.previous().span.start;
            let mut expression = self.with_nesting(|parser| parser.expression(0))?;
            let end = self
                .expect(TokenKind::RightParen, "expected ')' after expression")?
                .span
                .end;
            expression.span = SourceSpan { start, end };
            return Ok(expression);
        }
        if self.check(TokenKind::Identifier) {
            if self.peek(1).kind == TokenKind::LeftParen {
                return self.call_expression();
            }
            let value = self.lvalue()?;
            let span = value.span;
            return Ok(Expr {
                kind: ExprKind::Variable(value),
                span,
            });
        }
        let token = self.advance();
        let literal = match token.kind {
            TokenKind::IntegerLiteral => Literal::Integer(parse_integer(&token)?),
            TokenKind::RealLiteral => Literal::Real(token.lexeme.parse().map_err(|_| {
                Diagnostic::new(DiagnosticKind::Syntax, "invalid real literal", token.span)
            })?),
            TokenKind::CharacterLiteral => Literal::Character(parse_character(&token)?),
            TokenKind::StringLiteral => Literal::String(decode_quoted(&token.lexeme, '"')),
            TokenKind::True => Literal::Logical(true),
            TokenKind::False => Literal::Logical(false),
            _ => {
                return Err(Diagnostic::new(
                    DiagnosticKind::Syntax,
                    "expected an expression",
                    token.span,
                ));
            }
        };
        Ok(Expr {
            kind: ExprKind::Literal(literal),
            span: token.span,
        })
    }
}
