use crate::{DataType, ast::*};

/// Structural information for a source line. Locations are one-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorConstruct {
    Program,
    Function,
    Procedure,
    VariableDeclaration,
    Assignment,
    Call,
    MethodCall,
    Import,
    Input,
    Output,
    Decision,
    Loop,
    Return,
    Unrecognized,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorCall {
    pub receiver: Option<String>,
    pub member: String,
    pub arguments: Vec<String>,
    pub library: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorDimension {
    pub lower_bound: Option<i64>,
    pub upper_bound: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorSymbol {
    pub name: String,
    pub type_name: String,
    pub is_constant: bool,
    pub by_reference: bool,
    pub dimensions: Vec<EditorDimension>,
    pub initializer: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLineAnalysis {
    pub line: usize,
    pub column: usize,
    pub construct: EditorConstruct,
    pub name: Option<String>,
    pub return_type: Option<String>,
    pub parameters: Vec<EditorSymbol>,
    pub variables: Vec<EditorSymbol>,
    pub call: Option<EditorCall>,
}

/// Inspects a line of an already parsed program, including nested statements.
pub fn editor_line(
    program: &Program,
    source: &str,
    line: usize,
) -> Option<EditorLineAnalysis> {
    if program.name_span.start.line == line {
        return Some(empty_analysis(
            line,
            program.name_span.start.column,
            EditorConstruct::Program,
        ));
    }
    if let Some(analysis) = analyze_declarations(&program.globals, line) {
        return Some(analysis);
    }
    if program.main.span.start.line == line || program.main.span.end.line == line {
        return Some(empty_analysis(line, 1, EditorConstruct::Program));
    }
    if let Some(analysis) = analyze_statements(&program.main.statements, source, line, None) {
        return Some(analysis);
    }

    for function in &program.functions {
        if let Some(analysis) = analyze_declarations(&function.locals, line) {
            return Some(analysis);
        }
        if line >= function.span.start.line && line < function.body.span.start.line {
            return Some(EditorLineAnalysis {
                line,
                column: if line == function.name_span.start.line {
                    function.name_span.start.column
                } else {
                    1
                },
                construct: EditorConstruct::Function,
                name: Some(function.name.clone()),
                return_type: function
                    .return_type
                    .map(|data_type| type_name(data_type).to_owned()),
                parameters: function
                    .parameters
                    .iter()
                    .flat_map(|declaration| source_symbols(declaration))
                    .collect(),
                variables: Vec::new(),
                call: None,
            });
        }
        if function.body.span.start.line == line || function.body.span.end.line == line {
            return Some(empty_analysis(line, 1, EditorConstruct::Program));
        }
        if let Some(analysis) = analyze_statements(
            &function.body.statements,
            source,
            line,
            function.return_type.map(type_name),
        ) {
            return Some(analysis);
        }
    }
    None
}

fn analyze_declarations(declarations: &[VariableDecl], line: usize) -> Option<EditorLineAnalysis> {
    let matching = declarations
        .iter()
        .filter(|declaration| declaration.span.start.line == line)
        .collect::<Vec<_>>();
    let first = *matching.first()?;
    Some(EditorLineAnalysis {
        line,
        column: first
            .names
            .first()
            .map_or(first.span.start.column, |name| name.span.start.column),
        construct: EditorConstruct::VariableDeclaration,
        name: None,
        return_type: None,
        parameters: Vec::new(),
        variables: matching.into_iter().flat_map(source_symbols).collect(),
        call: None,
    })
}

fn source_symbols(declaration: &VariableDecl) -> Vec<EditorSymbol> {
    declaration
        .names
        .iter()
        .map(|name| EditorSymbol {
            name: name.name.clone(),
            type_name: type_name(declaration.data_type).to_owned(),
            is_constant: false,
            by_reference: false,
            dimensions: declaration
                .dimensions
                .iter()
                .map(|size| EditorDimension {
                    lower_bound: Some(0),
                    upper_bound: size
                        .checked_sub(1)
                        .and_then(|upper| i64::try_from(upper).ok()),
                })
                .collect(),
            initializer: None,
        })
        .collect()
}

fn analyze_statements(
    statements: &[Statement],
    source: &str,
    line: usize,
    return_type: Option<&str>,
) -> Option<EditorLineAnalysis> {
    statements
        .iter()
        .find_map(|statement| analyze_statement(statement, source, line, return_type))
}

fn analyze_statement(
    statement: &Statement,
    source: &str,
    line: usize,
    return_type: Option<&str>,
) -> Option<EditorLineAnalysis> {
    if let Statement::Sequence { statements, .. } = statement
        && let Some(analysis) = analyze_statements(statements, source, line, return_type)
    {
        return Some(analysis);
    }
    let span = statement.span();
    if span.start.line == line {
        let (construct, name) = match statement {
            Statement::Assign { target, value, .. } => {
                let is_input = is_call_named(value, "leia");
                (
                    if is_input {
                        EditorConstruct::Input
                    } else {
                        EditorConstruct::Assignment
                    },
                    Some(if is_input {
                        "leia".to_owned()
                    } else {
                        target.name.clone()
                    }),
                )
            }
            Statement::Call { call, .. } => {
                let command = match &call.kind {
                    ExprKind::Call { name, .. } => Some(name.clone()),
                    _ => None,
                };
                let construct = if is_call_named(call, "imprima") {
                    EditorConstruct::Output
                } else if is_call_named(call, "leia") {
                    EditorConstruct::Input
                } else {
                    EditorConstruct::Call
                };
                (
                    construct,
                    (matches!(construct, EditorConstruct::Input | EditorConstruct::Output))
                        .then(|| command.unwrap_or_default()),
                )
            }
            Statement::Return { .. } => (EditorConstruct::Return, None),
            Statement::If { .. } => (EditorConstruct::Decision, Some("se".to_owned())),
            Statement::While { .. } => (EditorConstruct::Loop, Some("enquanto".to_owned())),
            Statement::Repeat { .. } => (EditorConstruct::Loop, Some("repita".to_owned())),
            Statement::For { .. } => (EditorConstruct::Loop, Some("para".to_owned())),
            Statement::Sequence { .. } => (EditorConstruct::Other, None),
        };
        return Some(EditorLineAnalysis {
            line,
            column: span.start.column,
            construct,
            name,
            return_type: if construct == EditorConstruct::Return {
                return_type.map(str::to_owned)
            } else {
                None
            },
            parameters: Vec::new(),
            variables: Vec::new(),
            call: match statement {
                Statement::Call { call, .. } => source_call(source, call),
                Statement::Assign { value, .. } if construct == EditorConstruct::Input => {
                    source_call(source, value)
                }
                _ => None,
            },
        });
    }

    match statement {
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => analyze_statement(then_branch, source, line, return_type).or_else(|| {
            else_branch
                .as_deref()
                .and_then(|branch| analyze_statement(branch, source, line, return_type))
        }),
        Statement::While { body, .. }
        | Statement::Repeat { body, .. }
        | Statement::For { body, .. } => analyze_statement(body, source, line, return_type),
        Statement::Sequence { statements, .. } => {
            analyze_statements(statements, source, line, return_type)
        }
        Statement::Assign { .. } | Statement::Call { .. } | Statement::Return { .. } => None,
    }
}

fn source_call(source: &str, expression: &Expr) -> Option<EditorCall> {
    let ExprKind::Call { name, .. } = &expression.kind else {
        return None;
    };
    let at = expression.span.start;
    Some(EditorCall {
        receiver: None,
        member: name.clone(),
        arguments: crate::call_arguments(source, at.line, at.column),
        library: None,
    })
}

fn is_call_named(expression: &Expr, expected: &str) -> bool {
    matches!(&expression.kind, ExprKind::Call { name, .. } if name.eq_ignore_ascii_case(expected))
}

fn empty_analysis(line: usize, column: usize, construct: EditorConstruct) -> EditorLineAnalysis {
    EditorLineAnalysis {
        line,
        column,
        construct,
        name: None,
        return_type: None,
        parameters: Vec::new(),
        variables: Vec::new(),
        call: None,
    }
}

fn type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Integer => "inteiro",
        DataType::Real => "real",
        DataType::Character => "caractere",
        DataType::Literal => "literal",
        DataType::Logical => "lógico",
    }
}
