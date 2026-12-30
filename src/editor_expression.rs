use crate::SourceSpan;
use crate::ast::*;

/// Source text used to explain a selected statement.
/// The target is provided for assignments and input operations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorExpression {
    pub text: Option<String>,
    pub target: Option<String>,
    /// UTF-8 byte range of the first decimal integer literal in text, excluding its sign.
    pub integer_range: Option<std::ops::Range<usize>>,
}

fn integer_range(text: &str) -> Option<std::ops::Range<usize>> {
    use crate::syntax::lexer::TokenKind;
    crate::syntax::lexer::lex(text)
        .ok()?
        .into_iter()
        .find_map(|token| {
            if token.kind != TokenKind::IntegerLiteral {
                return None;
            }
            token.lexeme.parse::<i64>().ok()?;
            Some(token.span.start.byte_offset..token.span.end.byte_offset)
        })
}

fn text(source: &str, span: SourceSpan) -> Option<String> {
    let value = source
        .get(span.start.byte_offset..span.end.byte_offset)?
        .trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn arguments(source: &str, args: &[Expr]) -> Option<String> {
    let first = args.first()?;
    let last = args.last()?;
    text(
        source,
        SourceSpan {
            start: first.span.start,
            end: last.span.end,
        },
    )
}

/// Returns original expression text for the statement starting at a one-based position.
/// An invalid program or an unsupported statement returns None.
pub fn editor_expression(source: &str, line: usize, column: usize) -> Option<EditorExpression> {
    let program = crate::parse(source).ok()?;
    let mut statements: Vec<_> = program.main.statements.iter().collect();
    for function in &program.functions {
        statements.extend(&function.body.statements);
    }
    while let Some(statement) = statements.pop() {
        let at = statement.span().start;
        if (at.line, at.column) == (line, column) {
            let mut result = EditorExpression::default();
            match statement {
                Statement::Assign { target, value, .. } => {
                    result.target = text(source, target.span);
                    if matches!(&value.kind, ExprKind::Call { name, .. } if name.eq_ignore_ascii_case("leia"))
                    {
                        return Some(result);
                    }
                    result.text = text(source, value.span);
                }
                Statement::Call { call, .. } => {
                    let ExprKind::Call { name, args, .. } = &call.kind else {
                        return None;
                    };
                    if name.eq_ignore_ascii_case("leia") {
                        result.target = arguments(source, args);
                    } else if name.eq_ignore_ascii_case("imprima") {
                        result.text = arguments(source, args);
                    } else {
                        return None;
                    }
                }
                Statement::If { condition, .. }
                | Statement::While { condition, .. }
                | Statement::Repeat { condition, .. } => result.text = text(source, condition.span),
                Statement::Return {
                    value: Some(value), ..
                } => result.text = text(source, value.span),
                _ => return None,
            }
            result.integer_range = result.text.as_deref().and_then(integer_range);
            return Some(result);
        }
        match statement {
            Statement::Sequence {
                statements: body, ..
            } => statements.extend(body),
            Statement::If {
                then_branch,
                else_branch,
                ..
            } => {
                statements.push(then_branch);
                statements.extend(else_branch.iter().map(Box::as_ref));
            }
            Statement::While { body, .. }
            | Statement::Repeat { body, .. }
            | Statement::For { body, .. } => statements.push(body),
            _ => {}
        }
    }
    None
}
