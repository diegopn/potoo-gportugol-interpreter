use super::*;

impl<'a> Checker<'a> {
    pub(super) fn block(
        &self,
        block: &Block,
        locals: &Symbols,
        return_type: Option<DataType>,
        main: bool,
    ) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        for statement in &block.statements {
            if let Err(error) = self.statement(statement, locals, return_type, main) {
                diagnostics.push(error);
            }
        }
        diagnostics
    }

    fn statement(
        &self,
        statement: &Statement,
        locals: &Symbols,
        return_type: Option<DataType>,
        main: bool,
    ) -> Result<(), Diagnostic> {
        match statement {
            Statement::Sequence { statements, .. } => {
                for statement in statements {
                    self.statement(statement, locals, return_type, main)?;
                }
            }
            Statement::Assign { target, value, .. } => {
                let target_type = self.lvalue(target, locals)?;
                if !target_type.is_primitive() {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "a whole matrix cannot be assigned",
                        target.span,
                    ));
                }
                let value_type = self.expression(value, locals, Some(&target_type))?;
                if !target_type.compatible_with(&value_type) {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        format!("cannot assign {value_type:?} to {target_type:?}"),
                        value.span,
                    ));
                }
            }
            Statement::Call { call, .. } => {
                let ExprKind::Call {
                    name,
                    name_span,
                    args,
                } = &call.kind
                else {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "expected a function call",
                        call.span,
                    ));
                };
                self.call(name, *name_span, args, locals, None, call.span, false)?;
            }
            Statement::Return { value, span } => match (return_type, value) {
                (Some(expected), Some(value)) => {
                    if expected == DataType::Literal && is_untyped_leia(value) {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            "leia is incompatible with a literal return type",
                            value.span,
                        ));
                    }
                    let expected_type = Type::Primitive(expected);
                    let actual = self.expression(value, locals, Some(&expected_type))?;
                    if !expected_type.compatible_with(&actual) {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            format!("return value must be compatible with {expected:?}"),
                            value.span,
                        ));
                    }
                }
                (Some(_), None) => {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "a value-returning function must return a value",
                        *span,
                    ));
                }
                (None, Some(value)) => {
                    if main {
                        let expected = Type::Primitive(DataType::Integer);
                        let actual = self.expression(value, locals, None)?;
                        if actual != expected {
                            return Err(self.error(
                                DiagnosticKind::Type,
                                "the main block may only return an integer value",
                                value.span,
                            ));
                        }
                    } else {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            "a function without a return type cannot return a value",
                            *span,
                        ));
                    }
                }
                (None, None) if main => {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "the main block may only return an integer value",
                        *span,
                    ));
                }
                (None, None) => {}
            },
            Statement::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                self.condition(condition, locals)?;
                self.statement(then_branch, locals, return_type, main)?;
                if let Some(else_branch) = else_branch {
                    self.statement(else_branch, locals, return_type, main)?;
                }
            }
            Statement::While {
                condition, body, ..
            } => {
                self.condition(condition, locals)?;
                self.statement(body, locals, return_type, main)?;
            }
            Statement::Repeat {
                body, condition, ..
            } => {
                self.statement(body, locals, return_type, main)?;
                self.condition(condition, locals)?;
            }
            Statement::For {
                target,
                start,
                end,
                step,
                body,
                ..
            } => {
                let target_type = self.lvalue(target, locals)?;
                if target_type != Type::Primitive(DataType::Integer) {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "the for-loop variable must be an integer",
                        target.span,
                    ));
                }
                self.integer_expression(start, locals)?;
                self.integer_expression(end, locals)?;
                if *step == 0 {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "the for-loop step cannot be zero",
                        statement.span(),
                    ));
                }
                self.statement(body, locals, return_type, main)?;
            }
        }
        Ok(())
    }

    fn condition(&self, expression: &Expr, locals: &Symbols) -> Result<(), Diagnostic> {
        let expected = Type::Primitive(DataType::Logical);
        let actual = self.expression(expression, locals, Some(&expected))?;
        if !actual.is_primitive() {
            return Err(self.error(
                DiagnosticKind::Type,
                "a condition must evaluate to a primitive value",
                expression.span,
            ));
        }
        Ok(())
    }

    fn integer_expression(&self, expression: &Expr, locals: &Symbols) -> Result<(), Diagnostic> {
        let actual = self.expression(expression, locals, None)?;
        if actual != Type::Primitive(DataType::Integer) {
            return Err(self.error(
                DiagnosticKind::Type,
                "expected an integer expression",
                expression.span,
            ));
        }
        Ok(())
    }
}
