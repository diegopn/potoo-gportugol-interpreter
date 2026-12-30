use std::collections::HashMap;

/// A statically known index outside the bounds of a declared array.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantIndexViolation {
    pub name: String,
    pub index: i64,
    pub lower_bound: i64,
    pub upper_bound: i64,
    pub line: usize,
    pub column: usize,
}

// The public result has no scope information. Ambiguous names are omitted.
type Bounds = HashMap<String, Option<Vec<(i64, i64)>>>;

fn declare(bounds: &mut Bounds, name: &str, dimensions: Option<Vec<(i64, i64)>>) {
    bounds
        .entry(name.to_owned())
        .and_modify(|entry| *entry = None)
        .or_insert(dimensions);
}

fn check(
    bounds: &Bounds,
    name: &str,
    indices: &[i64],
    line: usize,
    column: usize,
    output: &mut Vec<ConstantIndexViolation>,
) {
    let Some(Some(dimensions)) = bounds.get(&name.to_owned()) else {
        return;
    };
    for (&index, &(lower_bound, upper_bound)) in indices.iter().zip(dimensions) {
        if !(lower_bound..=upper_bound).contains(&index) {
            output.push(ConstantIndexViolation {
                name: name.to_owned(),
                index,
                lower_bound,
                upper_bound,
                line,
                column,
            });
        }
    }
}

use crate::ast::*;

fn integer(expression: &Expr) -> Option<i64> {
    match &expression.kind {
        ExprKind::Literal(Literal::Integer(value)) => Some(*value),
        ExprKind::Unary {
            op: UnaryOp::Negative,
            value,
        } => integer(value)?.checked_neg(),
        ExprKind::Unary {
            op: UnaryOp::Positive,
            value,
        } => integer(value),
        _ => None,
    }
}

/// Reports only literal indices against unambiguous declarations in a complete program.
/// Invalid programs return no findings.
pub fn constant_index_violations(source: &str) -> Vec<ConstantIndexViolation> {
    let Ok(program) = crate::parse(source) else {
        return Vec::new();
    };
    let mut bounds = Bounds::new();
    for declaration in program
        .globals
        .iter()
        .chain(program.functions.iter().flat_map(|f| f.locals.iter()))
    {
        let dims = declaration
            .dimensions
            .iter()
            .map(|size| {
                let upper = i64::try_from(size.checked_sub(1)?).ok()?;
                Some((0, upper))
            })
            .collect::<Option<Vec<_>>>();
        for name in &declaration.names {
            declare(&mut bounds, &name.name, dims.clone());
        }
    }
    for function in &program.functions {
        for declaration in &function.parameters {
            for name in &declaration.names {
                declare(&mut bounds, &name.name, None);
            }
        }
    }
    let mut statements: Vec<_> = program.main.statements.iter().collect();
    for function in &program.functions {
        statements.extend(&function.body.statements);
    }
    let mut expressions = Vec::new();
    let mut places = Vec::new();
    while let Some(statement) = statements.pop() {
        match statement {
            Statement::Sequence {
                statements: body, ..
            } => statements.extend(body),
            Statement::Assign { target, value, .. } => {
                places.push(target);
                expressions.push(value);
            }
            Statement::Call { call, .. } => expressions.push(call),
            Statement::Return { value, .. } => expressions.extend(value.iter()),
            Statement::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                expressions.push(condition);
                statements.push(then_branch);
                statements.extend(else_branch.iter().map(Box::as_ref));
            }
            Statement::While {
                condition, body, ..
            }
            | Statement::Repeat {
                condition, body, ..
            } => {
                expressions.push(condition);
                statements.push(body);
            }
            Statement::For {
                target,
                start,
                end,
                body,
                ..
            } => {
                places.push(target);
                expressions.extend([start, end]);
                statements.push(body);
            }
        }
    }
    let mut output = Vec::new();
    loop {
        while let Some(place) = places.pop() {
            if let Some(indices) = place
                .indexes
                .iter()
                .map(integer)
                .collect::<Option<Vec<_>>>()
            {
                let at = place.name_span.start;
                check(
                    &bounds,
                    &place.name,
                    &indices,
                    at.line,
                    at.column,
                    &mut output,
                );
            }
            expressions.extend(&place.indexes);
        }
        let Some(expression) = expressions.pop() else {
            break;
        };
        match &expression.kind {
            ExprKind::Variable(place) => places.push(place),
            ExprKind::Call { args, .. } => expressions.extend(args),
            ExprKind::Unary { value, .. } => expressions.push(value),
            ExprKind::Binary { left, right, .. } => {
                expressions.extend([left.as_ref(), right.as_ref()])
            }
            _ => {}
        }
    }
    output.sort_by_key(|item| (item.line, item.column));
    output
}
