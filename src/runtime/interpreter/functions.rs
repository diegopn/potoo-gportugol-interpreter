use super::*;
use crate::builtins::Builtin;

impl<'a> Interpreter<'a> {
    pub(super) fn print(&mut self, args: &[Expr], span: SourceSpan) -> Result<(), Diagnostic> {
        let mut output = Vec::new();
        for argument in args {
            let value = self.expression(argument, None)?;
            let text = value.output_bytes().ok_or_else(|| {
                self.runtime_error("cannot print an entire matrix", argument.span)
            })?;
            let pending_bytes = output
                .len()
                .checked_add(text.len())
                .and_then(|bytes| bytes.checked_add(1))
                .and_then(|bytes| self.output_bytes.checked_add(bytes))
                .ok_or_else(|| self.runtime_error("output limit exceeded", span))?;
            if pending_bytes > self.options.max_output_bytes {
                return Err(self.runtime_error("output limit exceeded", span));
            }
            output.extend_from_slice(&text);
        }
        output.push(b'\n');
        self.write(&output, span)
    }

    pub(super) fn invoke(
        &mut self,
        name: &str,
        name_span: SourceSpan,
        args: &[Expr],
        expected: Option<DataType>,
        call_span: SourceSpan,
    ) -> Result<Option<Value>, Diagnostic> {
        match Builtin::from_name(name) {
            Some(Builtin::Print) => {
                self.print(args, call_span)?;
                Ok(None)
            }
            Some(Builtin::Read) => self.read_input(args, name_span.start, expected).map(Some),
            Some(Builtin::Absolute | Builtin::Round | Builtin::Power | Builtin::SquareRoot) => {
                self.standard_function(name, args, call_span).map(Some)
            }
            _ => self.call_function(name, name_span, args, call_span),
        }
    }

    pub(super) fn standard_function(
        &mut self,
        name: &str,
        args: &[Expr],
        span: SourceSpan,
    ) -> Result<Value, Diagnostic> {
        let builtin = Builtin::from_name(name).expect("standard function is registered");
        let expected = builtin
            .numeric_arity()
            .expect("standard function has numeric arguments");
        if args.len() != expected {
            return Err(self.runtime_error(
                format!(
                    "function '{name}' expects {expected} arguments, got {}",
                    args.len()
                ),
                span,
            ));
        }
        let mut values = args.iter().map(|argument| {
            self.expression(argument, Some(DataType::Real))?
                .convert(DataType::Real, argument.span)
        });
        let first = values.next().expect("numeric functions have arguments")?;
        let second = values.next().transpose()?;
        if builtin == Builtin::Round {
            let value = self.return_value.clone().map_or_else(
                || Value::zero(DataType::Real),
                |value| value.retag(DataType::Real),
            );
            self.return_value = Some(value.clone());
            return Ok(value);
        }
        let first = first.real().unwrap_or_default();
        let result = match builtin {
            Builtin::Absolute if first >= 0.0 => first,
            Builtin::Absolute => round_gpt_real(first.abs()),
            Builtin::Power => {
                let second = second.as_ref().expect("power has two arguments");
                let exponent = second.real().unwrap_or_default();
                if exponent == 0.0 {
                    1.0
                } else if exponent == 1.0 {
                    first
                } else if exponent == -1.0 {
                    if first == 0.0 {
                        return Err(self.runtime_error("division by zero", span));
                    }
                    round_gpt_real(1.0 / first)
                } else {
                    let count = second.integer().unwrap_or_default() as i32;
                    let mut result = 1.0;
                    for _ in 0..count {
                        self.tick(span)?;
                        result = round_gpt_real(result * first);
                    }
                    result
                }
            }
            Builtin::SquareRoot => {
                let n = first as i32;
                let mut x = 0.0;
                let mut xn = 0.0;
                let mut exact_root = None;
                for i in 0..=n {
                    self.tick(span)?;
                    let value = round_gpt_real(f64::from(i.wrapping_mul(i)) - first);
                    if value == 0.0 {
                        exact_root = Some(i);
                        break;
                    }
                    if value > 0.0 {
                        xn = round_gpt_real(f64::from(i.wrapping_add(i.wrapping_sub(1))) / 2.0);
                        break;
                    }
                }
                if let Some(exact_root) = exact_root {
                    f64::from(exact_root)
                } else {
                    let mut iterations = 0;
                    while iterations < 100 && x != xn {
                        self.tick(span)?;
                        iterations += 1;
                        x = xn;
                        let square = round_gpt_real(x * x);
                        let difference = round_gpt_real(square - f64::from(n));
                        let denominator = round_gpt_real(2.0 * x);
                        let quotient = round_gpt_real(difference / denominator);
                        xn = round_gpt_real(x - quotient);
                    }
                    xn
                }
            }
            _ => unreachable!(),
        };
        let value = Value::ComputedReal(result);
        self.return_value = Some(value.clone());
        Ok(value)
    }

    pub(super) fn call_function(
        &mut self,
        name: &str,
        name_span: SourceSpan,
        args: &[Expr],
        call_span: SourceSpan,
    ) -> Result<Option<Value>, Diagnostic> {
        let function = Rc::clone(self.functions.get(name).ok_or_else(|| {
            self.runtime_error(format!("function '{name}' is not declared"), name_span)
        })?);
        if self.call_depth >= self.options.max_call_depth {
            return Err(self.runtime_error("function call depth limit exceeded", call_span));
        }

        let allocation_base = self.allocated_array_elements;
        let result = (|| {
            let mut values = Vec::with_capacity(args.len());
            for (argument, (parameter, _)) in args.iter().zip(parameters(&function)) {
                let value = if let ExprKind::Variable(lvalue) = &argument.kind {
                    self.read_lvalue_reserved(lvalue, true)?
                } else {
                    self.expression(argument, Some(parameter.data_type))?
                };
                let value = match value {
                    value if parameter.dimensions.is_empty() => {
                        value.convert(parameter.data_type, argument.span)?
                    }
                    Value::Array {
                        dimensions, values, ..
                    } => Value::Array {
                        element: parameter.data_type,
                        dimensions,
                        values,
                    },
                    value => value,
                };
                values.push(value);
            }
            self.call_depth += 1;
            let result = self.run_function(&function, values);
            self.call_depth -= 1;
            result
        })();
        self.allocated_array_elements = allocation_base;
        result
    }

    pub(super) fn run_function(
        &mut self,
        function: &FunctionDecl,
        values: Vec<Value>,
    ) -> Result<Option<Value>, Diagnostic> {
        let allocation_base = self.allocated_array_elements;
        let frame = (|| {
            let mut scope = HashMap::new();
            for ((declaration, name), value) in parameters(function).zip(values) {
                scope.insert(
                    name.name.clone(),
                    Variable {
                        data_type: declaration.data_type,
                        dimensions: (!declaration.dimensions.is_empty())
                            .then(|| Rc::from(declaration.dimensions.as_slice())),
                        value,
                    },
                );
            }
            for declaration in &function.locals {
                for name in &declaration.names {
                    let value = self.zero_value(
                        declaration.data_type,
                        &declaration.dimensions,
                        declaration.span,
                    )?;
                    scope.insert(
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
            Ok::<_, Diagnostic>(scope)
        })();
        let scope = match frame {
            Ok(scope) => scope,
            Err(error) => {
                self.allocated_array_elements = allocation_base;
                return Err(error);
            }
        };

        self.scopes.push(scope);
        self.return_types.push(function.return_type);
        let execution = self.block(&function.body);
        self.return_types.pop();
        self.scopes.pop();
        self.allocated_array_elements = allocation_base;
        match execution? {
            Flow::Return(Some(value)) => function
                .return_type
                .map(|data_type| value.convert(data_type, function.span).map(Some))
                .unwrap_or_else(|| {
                    Err(self.runtime_error(
                        "function without a return type returned a value",
                        function.span,
                    ))
                }),
            Flow::Return(None) | Flow::Continue => {
                let Some(data_type) = function.return_type else {
                    return Ok(None);
                };
                let value = self
                    .return_value
                    .clone()
                    .map_or_else(|| Value::zero(data_type), |value| value.retag(data_type));
                self.return_value = Some(value.clone());
                Ok(Some(value))
            }
        }
    }

    pub(super) fn reserve_elements(
        &mut self,
        count: usize,
        span: SourceSpan,
    ) -> Result<(), Diagnostic> {
        let allocated = self
            .allocated_array_elements
            .checked_add(count)
            .ok_or_else(|| self.runtime_error("array element limit exceeded", span))?;
        if allocated > self.options.max_array_elements {
            return Err(self.runtime_error("array element limit exceeded", span));
        }
        self.allocated_array_elements = allocated;
        Ok(())
    }
}
