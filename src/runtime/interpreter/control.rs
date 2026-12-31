use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn new(
        io: &'a mut dyn RuntimeIo,
        options: ExecutionOptions,
        functions: Vec<FunctionDecl>,
        source_ranges: &'a [SourceRange],
    ) -> Self {
        Self {
            io,
            source_ranges,
            options,
            steps: 0,
            output_bytes: 0,
            variables: HashMap::new(),
            scopes: Vec::new(),
            functions: functions
                .into_iter()
                .map(|function| (function.name.clone(), Rc::new(function)))
                .collect(),
            call_depth: 0,
            return_types: Vec::new(),
            return_value: None,
            allocated_array_elements: 0,
            step_next: false,
            stopped: false,
        }
    }

    pub(super) fn run(
        &mut self,
        main: &Block,
        declarations: &[VariableDecl],
    ) -> Result<Option<i64>, Diagnostic> {
        self.declare_globals(declarations)?;
        self.return_types.push(Some(DataType::Integer));
        match self.block(main)? {
            Flow::Continue | Flow::Return(None) => Ok(None),
            Flow::Return(Some(value)) => value.integer().map(Some).ok_or_else(|| {
                Diagnostic::new(
                    DiagnosticKind::Runtime,
                    "the main block must return an integer value",
                    main.span,
                )
            }),
        }
    }

    pub(super) fn declare_globals(
        &mut self,
        declarations: &[VariableDecl],
    ) -> Result<(), Diagnostic> {
        for declaration in declarations {
            for name in &declaration.names {
                let value = self.zero_value(
                    declaration.data_type,
                    &declaration.dimensions,
                    declaration.span,
                )?;
                self.variables.insert(
                    name.name.clone(),
                    Variable {
                        data_type: declaration.data_type,
                        dimensions: (!declaration.dimensions.is_empty())
                            .then(|| Rc::from(declaration.dimensions.as_slice())),
                        value,
                    },
                );
            }
        }
        Ok(())
    }

    pub(super) fn zero_value(
        &mut self,
        data_type: DataType,
        dimensions: &[usize],
        span: SourceSpan,
    ) -> Result<Value, Diagnostic> {
        if dimensions.is_empty() {
            return Ok(Value::zero(data_type));
        }
        let count = dimensions
            .iter()
            .try_fold(1_usize, |total, dimension| total.checked_mul(*dimension))
            .ok_or_else(|| self.runtime_error("matrix size is too large", span))?;
        let allocated = self
            .allocated_array_elements
            .checked_add(count)
            .ok_or_else(|| self.runtime_error("array element limit exceeded", span))?;
        if allocated > self.options.max_array_elements {
            return Err(self.runtime_error("array element limit exceeded", span));
        }
        self.allocated_array_elements = allocated;
        Ok(Value::Array {
            element: data_type,
            dimensions: dimensions.to_vec(),
            values: vec![Value::zero(data_type); count],
        })
    }

    pub(super) fn block(&mut self, block: &Block) -> Result<Flow, Diagnostic> {
        for statement in &block.statements {
            match self.statement(statement)? {
                Flow::Continue => {}
                Flow::Return(value) => return Ok(Flow::Return(value)),
            }
        }
        Ok(Flow::Continue)
    }

    pub(super) fn statement(&mut self, statement: &Statement) -> Result<Flow, Diagnostic> {
        if let Statement::Sequence { statements, span } = statement {
            if statements.is_empty() {
                // Empty loop bodies still need execution budget and cancellation checks.
                self.tick(*span)?;
                return Ok(Flow::Continue);
            }
            for statement in statements {
                if let flow @ Flow::Return(_) = self.statement(statement)? {
                    return Ok(flow);
                }
            }
            return Ok(Flow::Continue);
        }
        self.tick(statement.span())?;
        self.before_statement(statement)?;
        match statement {
            Statement::Sequence { .. } => unreachable!("sequence is evaluated above"),
            Statement::Assign { target, value, .. } => {
                let target = self.resolve_lvalue(target)?;
                let result = self.expression(value, Some(target.data_type))?;
                self.assign_resolved(&target, result.convert(target.data_type, value.span)?)?;
            }
            Statement::Call { call, .. } => {
                if let ExprKind::Call {
                    name,
                    name_span,
                    args,
                } = &call.kind
                {
                    self.invoke(name, *name_span, args, None, call.span)?;
                }
            }
            Statement::Return { value, span } => {
                let return_type = self.return_types.last().copied().flatten();
                let value = value
                    .as_ref()
                    .map(|value| {
                        let data_type = return_type.ok_or_else(|| {
                            self.runtime_error("this function does not return a value", *span)
                        })?;
                        let result = self.expression(value, Some(data_type))?;
                        result.convert(data_type, value.span)
                    })
                    .transpose()?;
                if let Some(value) = &value {
                    self.return_value = Some(value.clone());
                }
                return Ok(Flow::Return(value));
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let condition = self.expression(condition, Some(DataType::Logical))?;
                let branch = if condition.truthy() {
                    Some(then_branch.as_ref())
                } else {
                    else_branch.as_deref()
                };
                if let Some(branch) = branch {
                    return self.statement(branch);
                }
            }
            Statement::While {
                condition, body, ..
            } => loop {
                if !self
                    .expression(condition, Some(DataType::Logical))?
                    .truthy()
                {
                    break;
                }
                if let Flow::Return(value) = self.statement(body)? {
                    return Ok(Flow::Return(value));
                }
            },
            Statement::Repeat {
                body, condition, ..
            } => loop {
                if let Flow::Return(value) = self.statement(body)? {
                    return Ok(Flow::Return(value));
                }
                if self
                    .expression(condition, Some(DataType::Logical))?
                    .truthy()
                {
                    break;
                }
            },
            Statement::For {
                target,
                start,
                end,
                step,
                body,
                ..
            } => return self.for_loop(target, start, end, *step, body),
        }
        Ok(Flow::Continue)
    }

    pub(super) fn for_loop(
        &mut self,
        target: &LValue,
        start: &Expr,
        end: &Expr,
        step: i64,
        body: &Statement,
    ) -> Result<Flow, Diagnostic> {
        let location = self.resolve_lvalue(target)?;
        let target_type = location.data_type;
        let start_value = self
            .expression(start, Some(target_type))?
            .convert(target_type, start.span)?;
        self.assign_resolved(&location, start_value)?;
        loop {
            let end_value = self
                .expression(end, Some(target_type))?
                .convert(target_type, end.span)?;
            let current = self.read_resolved(&location)?;
            let current_number = current.real().ok_or_else(|| {
                self.runtime_error("for-loop bounds must be numeric", target.span)
            })?;
            let end_number = end_value.real().ok_or_else(|| {
                self.runtime_error("for-loop bounds must be numeric", target.span)
            })?;
            if (step > 0 && current_number > end_number)
                || (step < 0 && current_number < end_number)
            {
                self.assign_resolved(&location, end_value)?;
                break;
            }
            if let Flow::Return(value) = self.statement(body)? {
                return Ok(Flow::Return(value));
            }
            let actual = self.read_resolved(&location)?;
            let next = self.add_step(actual, step, target_type, target.span)?;
            self.assign_resolved(&location, next)?;
        }
        Ok(Flow::Continue)
    }

    pub(super) fn add_step(
        &self,
        value: Value,
        step: i64,
        data_type: DataType,
        span: SourceSpan,
    ) -> Result<Value, Diagnostic> {
        if data_type == DataType::Real {
            Ok(Value::ComputedReal(round_gpt_real(
                value.real().unwrap_or(0.0) + step as f64,
            )))
        } else {
            let next = i64::from(
                (value
                    .integer()
                    .ok_or_else(|| self.runtime_error("invalid counter", span))?
                    as i32)
                    .wrapping_add(step as i32),
            );
            Value::Integer(next).convert(data_type, span)
        }
    }
}
