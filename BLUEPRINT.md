# G-Portugol — Architecture Blueprint

## Purpose and scope

Parses G-Portugol programs, checks types, and executes expressions, functions, control flow and I/O through RuntimeIo. This document describes the current local implementation and the boundaries future changes should preserve. The interpreter remains an independent Rust crate; IDE adapters and cross-interpreter orchestration belong outside this repository.

- Package: `potoo-gportugol-interpreter` `0.4.0`
- License: `GPL-3.0-or-later`
- Repository: https://github.com/diegopn/potoo-gportugol-interpreter
- Executable target(s):
- `potoo-gportugol`

## Runtime lifecycle

```text
source → lexer/parser → AST → type checker → interpreter → RuntimeIo
```

The command-line binary is an adapter: it parses arguments, reads source and options, constructs or selects the host, invokes the library API, and maps diagnostics or runtime failures to process output and exit status. Keep language semantics in the library rather than duplicating them in the CLI.

## Architectural boundaries

- **Syntax:** owns source text scanning, tokens, spans, grammar rules and AST construction. Parser diagnostics should retain source locations.
- **Analysis:** where present, validates names, types, declarations, purity, profiles or other static constraints before execution. It should not perform runtime I/O.
- **Runtime:** owns interpreter state, evaluation order, scope/storage, control flow and built-in dispatch. Keep host effects behind the existing host or I/O interfaces.
- **Language model:** AST, runtime values, types, diagnostics, source locations and domain state are the contracts between phases.
- **CLI:** owns filesystem/terminal integration, argument parsing and process exit behavior. It should call the public library API.

## Source map

The paths below are the current Rust source inventory. Responsibility is grouped by directory and should follow the module name; update this map when modules move or new execution phases are introduced.

- `src/analysis/mod.rs`
- `src/analysis/type_checker.rs`
- `src/analysis/type_checker/expressions.rs`
- `src/analysis/type_checker/statements.rs`
- `src/bin/potoo-gportugol.rs`
- `src/lib.rs`
- `src/runtime/interpreter/control.rs`
- `src/runtime/interpreter/expressions.rs`
- `src/runtime/interpreter/functions.rs`
- `src/runtime/interpreter/io.rs`
- `src/runtime/interpreter/lvalues.rs`
- `src/runtime/interpreter/mod.rs`
- `src/runtime/interpreter/sources.rs`
- `src/runtime/interpreter/value_helpers.rs`
- `src/runtime/mod.rs`
- `src/runtime/value.rs`
- `src/source.rs`
- `src/syntax/ast.rs`
- `src/syntax/lexer.rs`
- `src/syntax/mod.rs`
- `src/syntax/parser.rs`
- `src/syntax/parser/declarations.rs`
- `src/syntax/parser/expressions.rs`
- `src/syntax/parser/statements.rs`
- `src/types.rs`

## Public API and host boundary

The library surface and its host traits are defined in `src/lib.rs` and the modules it re-exports. Prefer the existing parse/check/execute entry points and host abstractions when embedding the interpreter. Host implementations may provide input, output, files, graphics, time, randomness, modules or other services only where the current API exposes them. Avoid global process state and keep host effects observable and testable.

Composed execution retains source ranges for the duration of the run. Debugger callbacks receive a zero-based source index, with the main source at index 0 and additional sources in caller-provided order. Event locations use offsets and coordinates relative to that source. Existing hosts may continue to implement the original callback through the default delegation.

## Diagnostics and failure behavior

- Syntax and analysis errors should identify the relevant source span or location where the current model supports it.
- Runtime errors should preserve the interpreter's established diagnostic type and exit behavior.
- Do not silently convert a language error into successful output; keep CLI formatting separate from diagnostic construction.
- When changing evaluation order, scope rules, built-ins or host calls, add a focused regression test for the observable behavior.

## Tests and verification

The integration-test files currently present are:

- `tests/arrays_and_functions.rs`
- `tests/cli.rs`
- `tests/compatibility.rs`
- `tests/debugger.rs`
- `tests/integer_semantics.rs`
- `tests/language_features.rs`
- `tests/lexer.rs`
- `tests/parser.rs`
- `tests/runtime_io.rs`
- `tests/standard_library.rs`
- `tests/type_checker.rs`

Use unit tests for local helpers and integration tests for language-visible behavior. CLI tests should cover argument handling, input/output and exit codes. Conformance tests should capture documented language semantics; performance tests should measure behavior without fragile wall-clock assertions. Before merging a structural change, run `cargo fmt --all -- --check` and `cargo test --locked --offline` from this crate root.

## Extension and change guide

1. Add or change tokens and grammar in the syntax modules; keep AST construction and source spans consistent.
2. Add static rules to the analysis phase when they can be checked without executing the program.
3. Add runtime semantics in the narrowest existing evaluator, statement, call or built-in module.
4. Add host capabilities only through the existing trait/interface; keep the CLI as one concrete adapter.
5. Add tests for the new syntax, semantic rule, runtime result, diagnostics and host effects as applicable.
6. Update the README's supported-language claims and this blueprint when externally visible behavior or architecture changes.

## Invariants to preserve

- Preserve the language behavior already covered by the test suite, including evaluation order, scope, numeric rules, input/output and diagnostics.
- Keep parser, analyzer, runtime and CLI responsibilities distinct.
- Keep the crate independently buildable with its declared dependencies; do not add a dependency for work already handled by the standard library without measured need.
- Keep resource-heavy or nondeterministic host effects behind explicit interfaces and keep tests deterministic.

## Signed operands after binary operators

Potoo requires parentheses around a unary sign immediately following a binary expression operator. For example, use `3 + (-2)` in place of `3 + -2`. A sign at the start of an expression, including an assignment value or a function argument, remains valid where the language supports it. Languages without expression grouping can use a separate variable for the signed value.

This is a Potoo policy where the original reference permits the unparenthesized form. Each interpreter owns its validation and diagnostic.
