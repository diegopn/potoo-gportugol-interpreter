#![doc = include_str!("../README.md")]

mod analysis;
mod runtime;
mod source;
mod syntax;
pub mod types;

pub(crate) use analysis::type_checker;
pub(crate) use runtime::{interpreter, value};
pub use syntax::ast;
pub(crate) use syntax::{lexer, parser};

pub use interpreter::{
    execute, execute_with_options, execute_with_sources, execute_with_sources_and_options,
};
pub use lexer::{Token, TokenKind, lex};
pub use parser::{parse, parse_with_options};
pub use source::{
    ControlAction, DataType, Diagnostic, DiagnosticKind, ExecutionEvent, ExecutionOptions,
    InputPrompt, PauseReason, RuntimeIo, SourceLocation, SourceSpan, VariableSnapshot,
};
pub use type_checker::check;
pub use types::Type;
