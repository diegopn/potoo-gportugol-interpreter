// Parse only source accepted by the native parser. Endings are used solely
// for editor suggestions and are never executed.
fn completion_program(source: &str) -> Option<crate::ast::Program> {
    if let Ok(program) = crate::parse_for_editor(source) {
        return Some(program);
    }
    let mut end = source.len();
    for _ in 0..16 {
        let prefix = &source[..end];
        let mut error_line = 0;
        for ending in &["fim", "fim-variáveis\ninício\nfim", "início\nfim"] {
            match crate::parse_for_editor(&format!("{prefix}\n{ending}")) {
                Ok(program) => return Some(program),
                Err(diagnostics) => {
                    for diagnostic in diagnostics {
                        error_line = error_line.max(diagnostic.span.start.line);
                    }
                }
            }
        }
        let line_start = prefix
            .match_indices('\n')
            .take(error_line.saturating_sub(1))
            .last()
            .map_or(0, |(index, _)| index + 1);
        if line_start == 0 {
            return None;
        }
        end = if line_start < end {
            line_start
        } else {
            prefix[..line_start - 1]
                .rfind('\n')
                .map_or(0, |index| index + 1)
        };
        if end == 0 {
            return None;
        }
    }
    None
}

/// Names available to completion in declaration order.
pub fn editor_declared_identifiers(source: &str) -> Vec<String> {
    let Some(program) = completion_program(source) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |name: &str| {
        if seen.insert(name.to_owned()) {
            names.push(name.to_owned());
        }
    };
    for declaration in &program.globals {
        for identifier in &declaration.names {
            add(&identifier.name);
        }
    }
    for function in &program.functions {
        add(&function.name);
        for declaration in function.parameters.iter().chain(&function.locals) {
            for identifier in &declaration.names {
                add(&identifier.name);
            }
        }
    }
    names
}
