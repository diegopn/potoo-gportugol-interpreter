use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use crate::{
    ControlAction, DataType, Diagnostic, DiagnosticKind, ExecutionEvent, ExecutionOptions,
    InputPrompt, PauseReason, RuntimeIo, SourceSpan, VariableSnapshot,
    ast::{
        BinaryOp, Block, Expr, ExprKind, FunctionDecl, LValue, Literal, Program, Statement,
        UnaryOp, VariableDecl,
    },
    lexer::{Token, lex},
    parser::{parse_tokens_with_options, parse_with_options},
    source::SourceLocation,
    type_checker::check,
    types::{is_numeric, promoted_numeric_type},
    value::Value,
};

mod control;
mod expressions;
mod functions;
mod io;
mod lvalues;
mod sources;
mod value_helpers;

use sources::{label_source_diagnostic, lex_sources};
use value_helpers::*;

pub fn execute(source: &str, io: &mut dyn RuntimeIo) -> Result<Option<i64>, Vec<Diagnostic>> {
    execute_with_options(source, io, ExecutionOptions::default())
}

/// Executes a main G-Portugol file followed by function-only source files.
///
/// GPT 1.4.0 composes these files as one program; the first file must contain
/// the algorithm and globals, and additional files may contribute functions.
pub fn execute_with_sources(
    main_source: &str,
    additional_sources: &[&str],
    io: &mut dyn RuntimeIo,
) -> Result<Option<i64>, Vec<Diagnostic>> {
    execute_with_sources_and_options(
        main_source,
        additional_sources,
        io,
        ExecutionOptions::default(),
    )
}

/// Executes composed G-Portugol source files with caller-configured limits.
pub fn execute_with_sources_and_options(
    main_source: &str,
    additional_sources: &[&str],
    io: &mut dyn RuntimeIo,
    options: ExecutionOptions,
) -> Result<Option<i64>, Vec<Diagnostic>> {
    let sources = std::iter::once(main_source)
        .chain(additional_sources.iter().copied())
        .collect::<Vec<_>>();
    let (tokens, ranges) = lex_sources(&sources)?;
    let program = parse_tokens_with_options(tokens, options).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| label_source_diagnostic(diagnostic, &ranges))
            .collect::<Vec<_>>()
    })?;
    execute_program(program, io, options, &ranges).map_err(|diagnostics| {
        diagnostics
            .into_iter()
            .map(|diagnostic| label_source_diagnostic(diagnostic, &ranges))
            .collect::<Vec<_>>()
    })
}

pub fn execute_with_options(
    source: &str,
    io: &mut dyn RuntimeIo,
    options: ExecutionOptions,
) -> Result<Option<i64>, Vec<Diagnostic>> {
    let program = parse_with_options(source, options)?;
    execute_program(program, io, options, &[])
}

fn execute_program<'a>(
    program: Program,
    io: &'a mut dyn RuntimeIo,
    options: ExecutionOptions,
    source_ranges: &'a [SourceRange],
) -> Result<Option<i64>, Vec<Diagnostic>> {
    check(&program)?;
    let Program {
        main,
        globals,
        functions,
        ..
    } = program;
    let mut interpreter = Interpreter::new(io, options, functions, source_ranges);
    match interpreter.run(&main, &globals) {
        Ok(exit_code) => Ok(exit_code),
        Err(_) if interpreter.stopped => Ok(None),
        Err(error) => Err(vec![error]),
    }
}

#[derive(Clone)]
struct Variable {
    data_type: DataType,
    dimensions: Option<Rc<[usize]>>,
    value: Value,
}

struct ResolvedLValue<'a> {
    name: &'a str,
    data_type: DataType,
    offset: Option<usize>,
    span: SourceSpan,
}

struct SourceRange {
    start: usize,
    end: usize,
    label: String,
}

enum Flow {
    Continue,
    Return(Option<Value>),
}

fn parameters(
    function: &FunctionDecl,
) -> impl Iterator<Item = (&VariableDecl, &crate::ast::Identifier)> {
    function.parameters.iter().flat_map(|declaration| {
        declaration
            .names
            .iter()
            .map(move |name| (declaration, name))
    })
}

struct Interpreter<'a> {
    io: &'a mut dyn RuntimeIo,
    source_ranges: &'a [SourceRange],
    options: ExecutionOptions,
    steps: u64,
    output_bytes: usize,
    variables: HashMap<String, Variable>,
    scopes: Vec<HashMap<String, Variable>>,
    functions: HashMap<String, Rc<FunctionDecl>>,
    call_depth: usize,
    return_types: Vec<Option<DataType>>,
    return_value: Option<Value>,
    allocated_array_elements: usize,
    step_next: bool,
    stopped: bool,
}
