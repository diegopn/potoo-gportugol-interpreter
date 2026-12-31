use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expr,
        expected: Option<DataType>,
    ) -> Result<Value, Diagnostic> {
        match &expression.kind {
            ExprKind::Literal(literal) => {
                let value = match literal {
                    Literal::Integer(value) => Value::Integer(*value),
                    Literal::Real(value) => Value::Real(*value),
                    Literal::Character(value) => {
                        let mut buffer = [0; 4];
                        Value::CharacterByte(value.encode_utf8(&mut buffer).as_bytes()[0] as i8)
                    }
                    Literal::String(value) => Value::Literal(value.clone()),
                    Literal::Logical(value) => Value::Logical(*value),
                };
                self.check_string(&value, expression.span)?;
                Ok(value)
            }
            ExprKind::Variable(lvalue) => self.read_lvalue(lvalue),
            ExprKind::Call {
                name,
                name_span,
                args,
            } => self
                .invoke(name, *name_span, args, expected, expression.span)?
                .ok_or_else(|| {
                    self.runtime_error(
                        format!("function '{name}' does not return a value"),
                        expression.span,
                    )
                }),
            ExprKind::Unary { op, value } => {
                let value = self.expression(value, None)?;
                self.unary(*op, value, expression.span)
            }
            ExprKind::Binary { op, left, right }
                if !matches!(left.kind, ExprKind::Binary { .. }) =>
            {
                let left = self.expression(left, None)?;
                let right = self.expression(right, None)?;
                self.binary(*op, left, right, expression.span)
            }
            ExprKind::Binary { .. } => {
                let (first, operations) = crate::ast::binary_left_spine(expression);
                let mut left_value = self.expression(first, None)?;
                for (op, right, span) in operations.into_iter().rev() {
                    let right_value = self.expression(right, None)?;
                    left_value = self.binary(op, left_value, right_value, span)?;
                }
                Ok(left_value)
            }
        }
    }

    pub(super) fn read_input(
        &mut self,
        args: &[Expr],
        source: SourceLocation,
        expected: Option<DataType>,
    ) -> Result<Value, Diagnostic> {
        if !args.is_empty() {
            return Err(self.runtime_error(
                "leia does not accept arguments",
                SourceSpan {
                    start: source,
                    end: source,
                },
            ));
        }
        let data_type = expected.unwrap_or(DataType::Literal);
        let source_index = self
            .source_ranges
            .partition_point(|range| range.start <= source.byte_offset)
            .saturating_sub(1);
        let mut local_source = source;
        if let Some(range) = self.source_ranges.get(source_index) {
            local_source.byte_offset = local_source.byte_offset.saturating_sub(range.start);
        }
        let prompt = InputPrompt {
            data_type,
            source: local_source,
        };
        let input = self
            .io
            .read_line_with_source_and_timeout(
                source_index,
                &prompt,
                Duration::from_millis(self.options.max_input_wait_millis),
            )
            .map_err(|message| {
                self.runtime_error(
                    format!("input failed: {message}"),
                    SourceSpan {
                        start: source,
                        end: source,
                    },
                )
            })?;
        let input = input.trim_end_matches(['\r', '\n']);
        let value = match data_type {
            DataType::Integer => Value::Integer(parse_integer_prefix(&input)),
            DataType::Real => Value::Real(parse_real_prefix(&input)),
            DataType::Character => {
                Value::CharacterByte(input.as_bytes().first().map_or(0, |byte| *byte as i8))
            }
            DataType::Literal => Value::Literal(input.to_owned()),
            DataType::Logical => Value::Logical(parse_logical(&input)),
        };
        self.check_string(
            &value,
            SourceSpan {
                start: source,
                end: source,
            },
        )?;
        Ok(value)
    }

    pub(super) fn unary(
        &self,
        operator: UnaryOp,
        value: Value,
        span: SourceSpan,
    ) -> Result<Value, Diagnostic> {
        match operator {
            UnaryOp::Positive => match value {
                Value::Integer(value) => Ok(Value::Integer(i64::from(value as i32))),
                Value::Real(value) | Value::ComputedReal(value) => {
                    Ok(Value::ComputedReal(round_gpt_real(value)))
                }
                value => Ok(value),
            },
            UnaryOp::Negative => match value {
                Value::Integer(value) => {
                    Ok(Value::Integer(i64::from((value as i32).wrapping_neg())))
                }
                Value::Real(value) | Value::ComputedReal(value) => {
                    Ok(Value::ComputedReal(round_gpt_real(-value)))
                }
                Value::Character(value) => Ok(Value::DeclaredType {
                    data_type: DataType::Character,
                    value: Box::new(Value::Integer(-i64::from(value as u32))),
                }),
                Value::CharacterByte(value) => Ok(Value::DeclaredType {
                    data_type: DataType::Character,
                    value: Box::new(Value::Integer(i64::from(value).wrapping_neg())),
                }),
                Value::DeclaredType {
                    data_type: DataType::Character,
                    value,
                } => {
                    let value = value
                        .integer()
                        .ok_or_else(|| self.runtime_error("invalid unary minus operand", span))?
                        as i32;
                    Ok(Value::DeclaredType {
                        data_type: DataType::Character,
                        value: Box::new(Value::Integer(i64::from(value.wrapping_neg()))),
                    })
                }
                Value::Logical(value) => Ok(Value::LogicalNumber(if value { -1 } else { 0 })),
                Value::LogicalNumber(value) => Ok(Value::LogicalNumber(value.wrapping_neg())),
                _ => Err(self.runtime_error("invalid unary minus operand", span)),
            },
            UnaryOp::Not => Ok(Value::Logical(match value {
                Value::Literal(value) => parse_real_prefix(&value) == 0.0,
                Value::NullLiteral => true,
                _ => !value.truthy(),
            })),
            UnaryOp::BitwiseNot => {
                let data_type = value.data_type();
                let value = value
                    .integer()
                    .ok_or_else(|| self.runtime_error("invalid bitwise not operand", span))?
                    as i32;
                Ok(match data_type {
                    Some(DataType::Character) => Value::CharacterByte((!value) as i8),
                    Some(DataType::Logical) => Value::LogicalNumber(!value),
                    _ => Value::Integer(i64::from(!value)),
                })
            }
        }
    }

    pub(super) fn binary(
        &self,
        operator: BinaryOp,
        left: Value,
        right: Value,
        span: SourceSpan,
    ) -> Result<Value, Diagnostic> {
        let left_type = left
            .data_type()
            .ok_or_else(|| self.runtime_error("invalid matrix operand", span))?;
        let right_type = right
            .data_type()
            .ok_or_else(|| self.runtime_error("invalid matrix operand", span))?;
        let left_real = left.real();
        let right_real = right.real();
        let numeric = is_numeric(left_type) && is_numeric(right_type);
        let literal_pair = matches!(
            (&left, &right),
            (
                Value::Literal(_) | Value::NullLiteral,
                Value::Literal(_) | Value::NullLiteral
            )
        );
        match operator {
            BinaryOp::Or => Ok(Value::Logical(left.truthy() || right.truthy())),
            BinaryOp::And => Ok(Value::Logical(left.truthy() && right.truthy())),
            BinaryOp::BitwiseOr | BinaryOp::BitwiseXor | BinaryOp::BitwiseAnd => {
                let left = left.integer().ok_or_else(|| {
                    self.runtime_error("bitwise operators require integers", span)
                })?;
                let right = right.integer().ok_or_else(|| {
                    self.runtime_error("bitwise operators require integers", span)
                })?;
                Ok(Value::Integer(i64::from(match operator {
                    BinaryOp::BitwiseOr => (left as i32) | (right as i32),
                    BinaryOp::BitwiseXor => (left as i32) ^ (right as i32),
                    _ => (left as i32) & (right as i32),
                })))
            }
            BinaryOp::Equal | BinaryOp::NotEqual if numeric || literal_pair => {
                let equal = if literal_pair {
                    literal_equal(&left, &right)
                } else if left_type == DataType::Real || right_type == DataType::Real {
                    left_real == right_real
                } else {
                    left.integer() == right.integer()
                };
                Ok(Value::Logical(if operator == BinaryOp::Equal {
                    equal
                } else {
                    !equal
                }))
            }
            BinaryOp::Less | BinaryOp::LessEqual | BinaryOp::Greater | BinaryOp::GreaterEqual
                if numeric || literal_pair =>
            {
                let result = if literal_pair {
                    let ordering = literal_length(&left).cmp(&literal_length(&right));
                    match operator {
                        BinaryOp::Less => ordering.is_lt(),
                        BinaryOp::LessEqual => !ordering.is_gt(),
                        BinaryOp::Greater => ordering.is_gt(),
                        _ => !ordering.is_lt(),
                    }
                } else if left_type == DataType::Real || right_type == DataType::Real {
                    let (left, right) = (left_real.unwrap_or(0.0), right_real.unwrap_or(0.0));
                    match operator {
                        BinaryOp::Less => left < right,
                        BinaryOp::LessEqual => left <= right,
                        BinaryOp::Greater => left > right,
                        _ => left >= right,
                    }
                } else {
                    let ordering = left.integer().cmp(&right.integer());
                    match operator {
                        BinaryOp::Less => ordering.is_lt(),
                        BinaryOp::LessEqual => !ordering.is_gt(),
                        BinaryOp::Greater => ordering.is_gt(),
                        _ => !ordering.is_lt(),
                    }
                };
                Ok(Value::Logical(result))
            }
            BinaryOp::Remainder
                if numeric && left_type != DataType::Real && right_type != DataType::Real =>
            {
                let left = left
                    .integer()
                    .ok_or_else(|| self.runtime_error("invalid numeric operand", span))?
                    as i32;
                let right = right
                    .integer()
                    .ok_or_else(|| self.runtime_error("invalid numeric operand", span))?
                    as i32;
                if right == 0 {
                    return Err(self.runtime_error("division by zero", span));
                }
                Ok(Value::Integer(i64::from(left.wrapping_rem(right))))
            }
            BinaryOp::Add | BinaryOp::Subtract | BinaryOp::Multiply | BinaryOp::Divide
                if numeric =>
            {
                let result_type = promoted_numeric_type(left_type, right_type);
                if result_type == DataType::Real {
                    let left = left_real.unwrap_or(0.0);
                    let right = right_real.unwrap_or(0.0);
                    if operator == BinaryOp::Divide && right == 0.0 {
                        return Err(self.runtime_error("division by zero", span));
                    }
                    Ok(Value::ComputedReal(round_gpt_real(match operator {
                        BinaryOp::Add => left + right,
                        BinaryOp::Subtract => left - right,
                        BinaryOp::Multiply => left * right,
                        BinaryOp::Divide => left / right,
                        _ => unreachable!(),
                    })))
                } else {
                    let left = left
                        .integer()
                        .ok_or_else(|| self.runtime_error("invalid numeric operand", span))?;
                    let right = right
                        .integer()
                        .ok_or_else(|| self.runtime_error("invalid numeric operand", span))?;
                    if operator == BinaryOp::Divide && right == 0 {
                        return Err(self.runtime_error("division by zero", span));
                    }
                    let (left, right) = (left as i32, right as i32);
                    let result = match operator {
                        BinaryOp::Add => left.wrapping_add(right),
                        BinaryOp::Subtract => left.wrapping_sub(right),
                        BinaryOp::Multiply => left.wrapping_mul(right),
                        BinaryOp::Divide => left.wrapping_div(right),
                        _ => unreachable!(),
                    };
                    Value::Integer(i64::from(result)).convert(result_type, span)
                }
            }
            _ => Err(self.runtime_error("invalid operands for operator", span)),
        }
    }
}
