use super::*;

impl<'a> Checker<'a> {
    pub(super) fn expression(
        &self,
        expression: &Expr,
        locals: &Symbols,
        expected: Option<&Type>,
    ) -> Result<Type, Diagnostic> {
        match &expression.kind {
            ExprKind::Literal(literal) => Ok(Type::Primitive(match literal {
                Literal::Integer(_) => DataType::Integer,
                Literal::Real(_) => DataType::Real,
                Literal::Character(_) => DataType::Character,
                Literal::String(_) => DataType::Literal,
                Literal::Logical(_) => DataType::Logical,
            })),
            ExprKind::Variable(value) => self.lvalue(value, locals),
            ExprKind::Call {
                name,
                name_span,
                args,
            } => self
                .call(
                    name,
                    *name_span,
                    args,
                    locals,
                    expected,
                    expression.span,
                    true,
                )?
                .ok_or_else(|| {
                    self.error(
                        DiagnosticKind::Type,
                        format!("function '{name}' does not return a value"),
                        expression.span,
                    )
                }),
            ExprKind::Unary { op, value } => {
                if is_untyped_leia(value) {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "leia cannot be used as a unary operand",
                        expression.span,
                    ));
                }
                let value_type = self.expression(value, locals, None)?;
                let data_type = self.scalar_type(&value_type, value.span)?;
                match op {
                    UnaryOp::Positive | UnaryOp::Negative if is_numeric(data_type) => {
                        Ok(Type::Primitive(data_type))
                    }
                    UnaryOp::Not if is_numeric(data_type) || data_type == DataType::Literal => {
                        Ok(Type::Primitive(DataType::Logical))
                    }
                    UnaryOp::BitwiseNot if is_numeric(data_type) && data_type != DataType::Real => {
                        Ok(Type::Primitive(data_type))
                    }
                    _ => Err(self.error(
                        DiagnosticKind::Type,
                        "invalid operand type for unary operator",
                        expression.span,
                    )),
                }
            }
            ExprKind::Binary { .. } => {
                let (first, operations) = crate::ast::binary_left_spine(expression);
                for (index, (_, right, span)) in operations.iter().enumerate() {
                    if is_untyped_leia(right)
                        || (index + 1 == operations.len() && is_untyped_leia(first))
                    {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            "leia cannot be used as a binary operand",
                            *span,
                        ));
                    }
                }
                let mut left_type = self.expression(first, locals, None)?;
                for (op, right, span) in operations.into_iter().rev() {
                    let right_type = self.expression(right, locals, None)?;
                    left_type = self.binary_type(op, left_type, right_type, span)?;
                }
                Ok(left_type)
            }
        }
    }

    fn binary_type(
        &self,
        operator: BinaryOp,
        left: Type,
        right: Type,
        span: SourceSpan,
    ) -> Result<Type, Diagnostic> {
        let left_data = self.scalar_type(&left, span)?;
        let right_data = self.scalar_type(&right, span)?;
        let numeric = is_numeric(left_data) && is_numeric(right_data);
        let literals = left_data == DataType::Literal && right_data == DataType::Literal;
        let data_type = match operator {
            BinaryOp::Or | BinaryOp::And if numeric || literals => DataType::Logical,
            BinaryOp::BitwiseOr | BinaryOp::BitwiseXor | BinaryOp::BitwiseAnd
                if numeric && left_data != DataType::Real && right_data != DataType::Real =>
            {
                promoted_semantic_numeric_type(left_data, right_data)
            }
            BinaryOp::Equal | BinaryOp::NotEqual if numeric || literals => DataType::Logical,
            BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual
                if numeric || literals =>
            {
                DataType::Logical
            }
            BinaryOp::Remainder
                if numeric && left_data != DataType::Real && right_data != DataType::Real =>
            {
                promoted_semantic_numeric_type(left_data, right_data)
            }
            BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide
                if numeric =>
            {
                promoted_semantic_numeric_type(left_data, right_data)
            }
            _ => {
                return Err(self.error(
                    DiagnosticKind::Type,
                    "incompatible operand types for operator",
                    span,
                ));
            }
        };
        Ok(Type::Primitive(data_type))
    }

    pub(super) fn call(
        &self,
        name: &str,
        name_span: SourceSpan,
        args: &[Expr],
        locals: &Symbols,
        expected: Option<&Type>,
        call_span: SourceSpan,
        value_required: bool,
    ) -> Result<Option<Type>, Diagnostic> {
        match name {
            "imprima" => {
                if args.is_empty() {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "imprima requires at least one argument",
                        call_span,
                    ));
                }
                for argument in args {
                    let argument_type = self.expression(argument, locals, None)?;
                    if !argument_type.is_primitive() {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            "imprima only accepts primitive values",
                            argument.span,
                        ));
                    }
                }
                return if value_required {
                    Err(self.error(
                        DiagnosticKind::Type,
                        "imprima does not return a value",
                        call_span,
                    ))
                } else {
                    Ok(None)
                };
            }
            "leia" => {
                if !args.is_empty() {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        "leia does not accept arguments",
                        call_span,
                    ));
                }
                return Ok(Some(Type::Primitive(match expected {
                    Some(Type::Primitive(data_type)) => *data_type,
                    None => DataType::Literal,
                    _ => {
                        return Err(self.error(
                            DiagnosticKind::Type,
                            "leia needs a primitive target type",
                            call_span,
                        ));
                    }
                })));
            }
            _ => {}
        }

        let parameter_count = match name {
            "absoluto" | "arredonda" | "raiz_quadrada" => Some(1),
            "potencia" => Some(2),
            _ => None,
        };
        if let Some(parameter_count) = parameter_count {
            if args.len() != parameter_count {
                return Err(self.error(
                    DiagnosticKind::Type,
                    format!(
                        "function '{name}' expects {parameter_count} arguments, got {}",
                        args.len()
                    ),
                    call_span,
                ));
            }
            let expected = Type::Primitive(DataType::Real);
            for argument in args {
                let actual = self.expression(argument, locals, Some(&expected))?;
                if !expected.compatible_with(&actual) {
                    return Err(self.error(
                        DiagnosticKind::Type,
                        format!("argument is incompatible with function '{name}'"),
                        argument.span,
                    ));
                }
            }
            return Ok(Some(expected));
        }

        let Some(signature) = self.functions.get(name) else {
            return Err(self.error(
                DiagnosticKind::Type,
                format!("function '{name}' is not declared"),
                name_span,
            ));
        };
        if args.len() != signature.parameters.len() {
            return Err(self.error(
                DiagnosticKind::Type,
                format!(
                    "function '{name}' expects {} arguments, got {}",
                    signature.parameters.len(),
                    args.len()
                ),
                call_span,
            ));
        }
        for (argument, parameter_type) in args.iter().zip(&signature.parameters) {
            if parameter_type == &Type::Primitive(DataType::Literal) && is_untyped_leia(argument) {
                return Err(self.error(
                    DiagnosticKind::Type,
                    format!("argument is incompatible with parameter of '{name}'"),
                    argument.span,
                ));
            }
            let actual = self.expression(argument, locals, Some(parameter_type))?;
            if !parameter_type.compatible_with(&actual) {
                return Err(self.error(
                    DiagnosticKind::Type,
                    format!("argument is incompatible with parameter of '{name}'"),
                    argument.span,
                ));
            }
        }
        let Some(return_type) = signature.return_type else {
            return if value_required {
                Err(self.error(
                    DiagnosticKind::Type,
                    format!("function '{name}' does not return a value"),
                    name_span,
                ))
            } else {
                Ok(None)
            };
        };
        Ok(Some(Type::Primitive(return_type)))
    }

    pub(super) fn lvalue(&self, lvalue: &LValue, locals: &Symbols) -> Result<Type, Diagnostic> {
        let Some(declared) = locals
            .get(&lvalue.name)
            .or_else(|| self.globals.get(&lvalue.name))
        else {
            return Err(self.error(
                DiagnosticKind::Type,
                format!("variable '{}' is not declared", lvalue.name),
                lvalue.name_span,
            ));
        };
        let (element, dimensions) = match declared {
            Type::Array {
                element,
                dimensions,
            } => (element, dimensions),
            _ if lvalue.indexes.is_empty() => return Ok(declared.clone()),
            _ => {
                return Err(self.error(
                    DiagnosticKind::Type,
                    format!("scalar variable '{}' cannot be indexed", lvalue.name),
                    lvalue.span,
                ));
            }
        };
        if lvalue.indexes.len() > dimensions.len() {
            return Err(self.error(
                DiagnosticKind::Type,
                format!("too many indexes for '{}'", lvalue.name),
                lvalue.span,
            ));
        }
        for index in &lvalue.indexes {
            let index_type =
                self.expression(index, locals, Some(&Type::Primitive(DataType::Integer)))?;
            if !matches!(index_type, Type::Primitive(data_type) if is_numeric(data_type) && data_type != DataType::Real)
            {
                return Err(self.error(
                    DiagnosticKind::Type,
                    "matrix indexes must be integers",
                    index.span,
                ));
            }
        }
        if !lvalue.indexes.is_empty() && lvalue.indexes.len() < dimensions.len() {
            return Err(self.error(
                DiagnosticKind::Type,
                "matrix access must include every dimension",
                lvalue.span,
            ));
        }
        if lvalue.indexes.len() == dimensions.len() {
            Ok(Type::Primitive(*element))
        } else {
            Ok(Type::Array {
                element: *element,
                dimensions: dimensions[lvalue.indexes.len()..].to_vec(),
            })
        }
    }

    fn scalar_type(&self, ty: &Type, span: SourceSpan) -> Result<DataType, Diagnostic> {
        match ty {
            Type::Primitive(data_type) => Ok(*data_type),
            Type::Array { .. } => Err(self.error(
                DiagnosticKind::Type,
                "an entire matrix cannot be used as a value",
                span,
            )),
        }
    }
}
