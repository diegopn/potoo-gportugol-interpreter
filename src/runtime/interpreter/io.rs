use super::*;

impl<'a> Interpreter<'a> {
    pub(super) fn tick(&mut self, span: SourceSpan) -> Result<(), Diagnostic> {
        if self.io.should_stop() {
            return Err(self.runtime_error("execution cancelled", span));
        }
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.options.max_steps {
            return Err(self.runtime_error("execution step limit exceeded", span));
        }
        Ok(())
    }

    pub(super) fn before_statement(&mut self, statement: &Statement) -> Result<(), Diagnostic> {
        if !self.io.is_debugging() && !self.step_next {
            return Ok(());
        }
        let mut location = statement.span().start;
        let source_index = self
            .source_ranges
            .partition_point(|range| range.start <= location.byte_offset)
            .saturating_sub(1);
        if let Some(range) = self.source_ranges.get(source_index) {
            location.byte_offset = location.byte_offset.saturating_sub(range.start);
        }
        let event = ExecutionEvent {
            location,
            variables: self.visible_variables(),
            pause_reason: Some(if self.step_next {
                PauseReason::Step
            } else {
                PauseReason::Debugger
            }),
        };
        match self
            .io
            .on_execution_event_with_source(source_index, &event)
            .map_err(|message| {
                self.runtime_error(
                    format!("debugger control failed: {message}"),
                    statement.span(),
                )
            })? {
            ControlAction::Continue => self.step_next = false,
            ControlAction::Step => self.step_next = true,
            ControlAction::Stop => {
                self.stopped = true;
                return Err(self.runtime_error("execution stopped by debugger", statement.span()));
            }
        }
        Ok(())
    }

    pub(super) fn visible_variables(&self) -> Vec<VariableSnapshot> {
        let mut variables = std::collections::BTreeMap::new();
        for (name, variable) in &self.variables {
            variables.insert(name.clone(), snapshot_value(&variable.value));
        }
        if let Some(scope) = self.scopes.last() {
            for (name, variable) in scope {
                variables.insert(name.clone(), snapshot_value(&variable.value));
            }
        }
        variables
            .into_iter()
            .map(|(name, value)| VariableSnapshot { name, value })
            .collect()
    }

    pub(super) fn write(&mut self, text: &[u8], span: SourceSpan) -> Result<(), Diagnostic> {
        let next_total = self
            .output_bytes
            .checked_add(text.len())
            .ok_or_else(|| self.runtime_error("output limit exceeded", span))?;
        if next_total > self.options.max_output_bytes {
            return Err(self.runtime_error("output limit exceeded", span));
        }
        self.io.write_bytes(text);
        self.output_bytes = next_total;
        Ok(())
    }

    pub(super) fn check_string(&self, value: &Value, span: SourceSpan) -> Result<(), Diagnostic> {
        if matches!(value, Value::Literal(text) if text.len() > self.options.max_string_bytes) {
            return Err(self.runtime_error("string limit exceeded", span));
        }
        Ok(())
    }

    pub(super) fn runtime_error(&self, message: impl Into<String>, span: SourceSpan) -> Diagnostic {
        Diagnostic::new(DiagnosticKind::Runtime, message, span)
    }
}
