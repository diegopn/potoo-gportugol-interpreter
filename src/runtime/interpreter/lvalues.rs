use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn resolve_lvalue<'t>(
        &mut self,
        target: &'t LValue,
    ) -> Result<ResolvedLValue<'t>, Diagnostic> {
        let Some(variable) = self.variable(&target.name) else {
            return Err(self.runtime_error(
                format!("variable '{}' is not declared", target.name),
                target.name_span,
            ));
        };
        let (data_type, dimensions) = (variable.data_type, variable.dimensions.clone());
        let dimensions = dimensions.as_deref().unwrap_or_default();
        let offset = if dimensions.is_empty() {
            if !target.indexes.is_empty() {
                return Err(self.runtime_error("scalar variable cannot be indexed", target.span));
            }
            None
        } else {
            if dimensions.len() != target.indexes.len() {
                return Err(self.runtime_error(
                    "array assignment requires every dimension to be indexed",
                    target.span,
                ));
            }
            Some(self.array_offset(target, dimensions)?)
        };
        Ok(ResolvedLValue {
            name: &target.name,
            data_type,
            offset,
            span: target.span,
        })
    }

    pub(super) fn read_lvalue(&mut self, lvalue: &LValue) -> Result<Value, Diagnostic> {
        self.read_lvalue_reserved(lvalue, false)
    }

    pub(super) fn read_lvalue_reserved(
        &mut self,
        lvalue: &LValue,
        reserve: bool,
    ) -> Result<Value, Diagnostic> {
        let Some(dimensions) = self
            .variable(&lvalue.name)
            .map(|variable| variable.dimensions.clone())
        else {
            return Err(self.runtime_error(
                format!("variable '{}' is not declared", lvalue.name),
                lvalue.name_span,
            ));
        };
        let dimensions = dimensions.as_deref().unwrap_or_default();
        if lvalue.indexes.is_empty() {
            if reserve && !dimensions.is_empty() {
                let count = array_size(&dimensions)
                    .ok_or_else(|| self.runtime_error("matrix size is too large", lvalue.span))?;
                self.reserve_elements(count, lvalue.span)?;
            }
            return Ok(self
                .variable(&lvalue.name)
                .expect("variable was found above")
                .value
                .clone());
        }
        let prefix_offset = self.array_offset(lvalue, dimensions)?;
        if reserve && lvalue.indexes.len() < dimensions.len() {
            let count = array_size(&dimensions[lvalue.indexes.len()..])
                .ok_or_else(|| self.runtime_error("matrix size is too large", lvalue.span))?;
            self.reserve_elements(count, lvalue.span)?;
        }
        let variable = self
            .variable(&lvalue.name)
            .expect("variable was found above");
        let Value::Array {
            element,
            dimensions: _,
            values,
        } = &variable.value
        else {
            return Err(self.runtime_error("scalar variable cannot be indexed", lvalue.span));
        };
        if lvalue.indexes.len() == dimensions.len() {
            let value = values
                .get(prefix_offset)
                .cloned()
                .ok_or_else(|| self.runtime_error("matrix index is out of bounds", lvalue.span))?;
            return Ok(if value.data_type() == Some(*element) {
                value
            } else {
                Value::DeclaredType {
                    data_type: *element,
                    value: Box::new(value),
                }
            });
        }
        let remaining = &dimensions[lvalue.indexes.len()..];
        let count = array_size(remaining)
            .ok_or_else(|| self.runtime_error("matrix size is too large", lvalue.span))?;
        let start = prefix_offset
            .checked_mul(count)
            .ok_or_else(|| self.runtime_error("matrix size is too large", lvalue.span))?;
        let end = start
            .checked_add(count)
            .ok_or_else(|| self.runtime_error("matrix size is too large", lvalue.span))?;
        let slice = values
            .get(start..end)
            .ok_or_else(|| self.runtime_error("matrix index is out of bounds", lvalue.span))?;
        Ok(Value::Array {
            element: *element,
            dimensions: remaining.to_vec(),
            values: slice.to_vec(),
        })
    }

    pub(super) fn array_offset(
        &mut self,
        lvalue: &LValue,
        dimensions: &[usize],
    ) -> Result<usize, Diagnostic> {
        if lvalue.indexes.len() > dimensions.len() {
            return Err(self.runtime_error("too many indexes for matrix", lvalue.span));
        }
        let mut offset = 0_usize;
        for (dimension_index, (index, size)) in lvalue.indexes.iter().zip(dimensions).enumerate() {
            let value = self.expression(index, Some(DataType::Integer))?;
            let index_value = value
                .integer()
                .ok_or_else(|| self.runtime_error("matrix indexes must be integers", index.span))?;
            let index_value = usize::try_from(index_value)
                .ok()
                .filter(|index| index < size);
            let Some(index_value) = index_value else {
                return Err(self.runtime_error(
                    format!(
                        "matrix index is out of bounds for dimension {}",
                        dimension_index + 1
                    ),
                    index.span,
                ));
            };
            offset = offset
                .checked_mul(*size)
                .and_then(|value| value.checked_add(index_value))
                .ok_or_else(|| self.runtime_error("matrix index is too large", index.span))?;
        }
        Ok(offset)
    }

    pub(super) fn read_resolved(&self, target: &ResolvedLValue) -> Result<Value, Diagnostic> {
        let variable = self.variable(&target.name).ok_or_else(|| {
            self.runtime_error(
                format!("variable '{}' is not declared", target.name),
                target.span,
            )
        })?;
        match target.offset {
            None => Ok(variable.value.clone()),
            Some(offset) => match &variable.value {
                Value::Array { values, .. } => values.get(offset).cloned().ok_or_else(|| {
                    self.runtime_error("matrix index is out of bounds", target.span)
                }),
                _ => Err(self.runtime_error("invalid matrix storage", target.span)),
            },
        }
    }

    pub(super) fn assign_resolved(
        &mut self,
        target: &ResolvedLValue,
        value: Value,
    ) -> Result<(), Diagnostic> {
        let Some(variable) = self.variable_mut(&target.name) else {
            return Err(self.runtime_error(
                format!("variable '{}' is not declared", target.name),
                target.span,
            ));
        };
        match (&mut variable.value, target.offset) {
            (value_slot, None) => *value_slot = value,
            (Value::Array { values, .. }, Some(offset)) => {
                let slot = values.get_mut(offset).ok_or_else(|| {
                    Diagnostic::new(
                        DiagnosticKind::Runtime,
                        "matrix index is out of bounds",
                        target.span,
                    )
                })?;
                *slot = value;
            }
            (_, Some(_)) => {
                return Err(Diagnostic::new(
                    DiagnosticKind::Runtime,
                    "invalid matrix storage",
                    target.span,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn variable(&self, name: &str) -> Option<&Variable> {
        self.scopes
            .last()
            .and_then(|scope| scope.get(name))
            .or_else(|| self.variables.get(name))
    }

    pub(super) fn variable_mut(&mut self, name: &str) -> Option<&mut Variable> {
        if self
            .scopes
            .last()
            .is_some_and(|scope| scope.contains_key(name))
        {
            let scope = self.scopes.last_mut().expect("scope was found above");
            scope.get_mut(name)
        } else {
            self.variables.get_mut(name)
        }
    }
}
