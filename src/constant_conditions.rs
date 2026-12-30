/// A direct boolean literal used as a decision condition.
/// Positions are one-based character positions of the literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantCondition {
    pub value: bool,
    pub line: usize,
    pub column: usize,
}

use crate::ast::*;

/// Returns direct boolean conditions in decisions in a complete program.
pub fn constant_conditions(source: &str) -> Vec<ConstantCondition> {
    let Ok(program) = crate::parse(source) else {
        return Vec::new();
    };
    let mut statements: Vec<_> = program.main.statements.iter().collect();
    for function in &program.functions {
        statements.extend(&function.body.statements);
    }
    let mut output = Vec::new();
    while let Some(statement) = statements.pop() {
        match statement {
            Statement::Sequence {
                statements: body, ..
            } => statements.extend(body),
            Statement::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                if let ExprKind::Literal(Literal::Logical(value)) = condition.kind {
                    let at = condition.span.start;
                    output.push(ConstantCondition {
                        value,
                        line: at.line,
                        column: at.column,
                    });
                }
                statements.push(then_branch);
                statements.extend(else_branch.iter().map(Box::as_ref));
            }
            Statement::While { body, .. }
            | Statement::Repeat { body, .. }
            | Statement::For { body, .. } => statements.push(body),
            _ => {}
        }
    }
    output.sort_by_key(|item| (item.line, item.column));
    output
}
