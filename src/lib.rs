#![doc = include_str!("../README.md")]

mod constant_indices;
pub use constant_indices::{ConstantIndexViolation, constant_index_violations};
mod constant_conditions;
pub use constant_conditions::{ConstantCondition, constant_conditions};
mod editor_line;
pub use editor_line::{
    EditorCall, EditorConstruct, EditorDimension, EditorLineAnalysis, EditorSymbol, editor_line,
};
mod editor_tokens;
pub use editor_tokens::{EditorToken, EditorTokenKind, editor_tokens};
mod editor_expression;
pub use editor_expression::{EditorExpression, editor_expression};
/// Canonical spelling of the assignment operator for source presentation.
pub const ASSIGNMENT_OPERATOR: &str = ":=";

mod analysis;
mod builtins;
mod call_arguments;
mod runtime;
mod source;
mod syntax;
pub mod types;

pub(crate) use analysis::type_checker;
pub use call_arguments::call_arguments;
pub(crate) use runtime::{interpreter, value};
pub use syntax::ast;
pub(crate) use syntax::{lexer, parser};

pub use builtins::BUILTIN_FUNCTIONS;
pub use interpreter::{
    execute, execute_with_options, execute_with_sources, execute_with_sources_and_options,
};
pub use lexer::{LANGUAGE_KEYWORDS, Token, TokenKind, lex};
pub use parser::{parse, parse_with_options};
pub use source::{
    ControlAction, DataType, Diagnostic, DiagnosticKind, ExecutionEvent, ExecutionOptions,
    InputPrompt, PauseReason, RuntimeIo, SourceLocation, SourceSpan, VariableSnapshot,
};
pub use type_checker::check;

/// Returns the source span of an unterminated block comment, if present.
pub fn unclosed_block_comment(source: &str) -> Option<SourceSpan> {
    lexer::unclosed_block_comment(source)
}

/// Parses editor text with byte-preserving recovery spaces and an unfinished
/// trailing block comment. Use `unclosed_block_comment` to present its warning.
pub fn parse_for_editor(source: &str) -> Result<ast::Program, Vec<Diagnostic>> {
    let end = unclosed_block_comment(source).map_or(source.len(), |span| span.start.byte_offset);
    let tokens = lexer::lex_editor(&source[..end])?;
    parser::parse_tokens_with_options(tokens, ExecutionOptions::default())
}

/// Completes only the main block or conditionals at EOF for debugger recovery.
/// Open loops and functions are rejected. The result is parsed strictly before return.
pub fn complete_debug_prefix(source: &str) -> Option<String> {
    parser::complete_debug_prefix(source)
}

pub use types::Type;

mod editor;

pub use editor::{SourceRegion, SourceRegionKind};

/// Returns literal and comment ranges from the native lexer, including
/// unfinished regions. Returns None when cancelled.
pub fn editor_regions(source: &str, cancelled: &dyn Fn() -> bool) -> Option<Vec<SourceRegion>> {
    syntax::lexer::editor_regions(source, cancelled)
}

mod statement_range;
pub use statement_range::statement_range;

/// Whether the source begins with a function declaration, ignoring comments.
pub fn is_function_library(source: &str) -> bool {
    matches!(lexer::first_token_kind(source), Some(TokenKind::Function))
}

mod editor_identifiers;
pub use editor_identifiers::editor_declared_identifiers;

/// Whether this built-in output command appends a line break.
pub fn editor_output_line_break(name: &str) -> Option<bool> {
    matches!(
        builtins::Builtin::from_name(name),
        Some(builtins::Builtin::Print)
    )
    .then_some(true)
}
