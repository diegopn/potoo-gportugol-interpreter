use std::collections::HashMap;

use crate::{
    DataType, Diagnostic, DiagnosticKind, SourceSpan,
    ast::{
        BinaryOp, Block, Expr, ExprKind, LValue, Literal, Program, Statement, UnaryOp, VariableDecl,
    },
    types::{Type, is_numeric, promoted_semantic_numeric_type},
};

type Symbols = HashMap<String, Type>;

mod expressions;
mod statements;

#[derive(Clone)]
struct Signature {
    parameters: Vec<Type>,
    return_type: Option<DataType>,
    span: SourceSpan,
}

pub fn check(program: &Program) -> Result<(), Vec<Diagnostic>> {
    Checker::new(program).check()
}

struct Checker<'a> {
    program: &'a Program,
    globals: Symbols,
    functions: HashMap<String, Signature>,
}

impl<'a> Checker<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            globals: Symbols::new(),
            functions: HashMap::new(),
        }
    }

    fn check(mut self) -> Result<(), Vec<Diagnostic>> {
        for declaration in &self.program.globals {
            for name in &declaration.names {
                if is_builtin_function(&name.name) {
                    return Err(vec![self.error(
                        DiagnosticKind::Type,
                        format!("'{}' is already declared as a function", name.name),
                        name.span,
                    )]);
                }
            }
            Self::declare(declaration, &mut self.globals).map_err(|error| vec![error])?;
        }
        for function in &self.program.functions {
            let signature = Signature {
                parameters: function
                    .parameters
                    .iter()
                    .flat_map(|declaration| {
                        declaration.names.iter().map(|_| {
                            Type::from_declaration(declaration.data_type, &declaration.dimensions)
                        })
                    })
                    .collect(),
                return_type: function.return_type,
                span: function.name_span,
            };
            if self.globals.contains_key(&function.name)
                || is_builtin_function(&function.name)
                || self
                    .functions
                    .insert(function.name.clone(), signature)
                    .is_some()
            {
                return Err(vec![self.error(
                    DiagnosticKind::Type,
                    format!("function '{}' is already declared", function.name),
                    function.name_span,
                )]);
            }
        }

        let mut diagnostics = self.block(&self.program.main, &Symbols::new(), None, true);
        for function in &self.program.functions {
            let mut locals = Symbols::new();
            let mut declarations_valid = true;
            for declaration in function.parameters.iter().chain(&function.locals) {
                if let Err(error) = Self::declare(declaration, &mut locals) {
                    diagnostics.push(error);
                    declarations_valid = false;
                    break;
                }
            }
            if declarations_valid {
                diagnostics.extend(self.block(
                    &function.body,
                    &locals,
                    function.return_type,
                    false,
                ));
            }
        }
        if diagnostics.is_empty() {
            Ok(())
        } else {
            Err(diagnostics)
        }
    }

    fn declare(declaration: &VariableDecl, scope: &mut Symbols) -> Result<(), Diagnostic> {
        let ty = Type::from_declaration(declaration.data_type, &declaration.dimensions);
        if declaration.dimensions.contains(&0) {
            return Err(Diagnostic::new(
                DiagnosticKind::Type,
                "matrix dimensions must be greater than zero",
                declaration.span,
            ));
        }
        for name in &declaration.names {
            if scope.insert(name.name.clone(), ty.clone()).is_some() {
                return Err(Diagnostic::new(
                    DiagnosticKind::Type,
                    format!("'{}' is declared more than once in this scope", name.name),
                    name.span,
                ));
            }
        }
        Ok(())
    }

    fn error(
        &self,
        kind: DiagnosticKind,
        message: impl Into<String>,
        span: SourceSpan,
    ) -> Diagnostic {
        Diagnostic::new(kind, message, span)
    }
}

fn is_builtin_function(name: &str) -> bool {
    matches!(
        name,
        "leia" | "imprima" | "absoluto" | "arredonda" | "potencia" | "raiz_quadrada"
    )
}

fn is_untyped_leia(expression: &Expr) -> bool {
    matches!(
        &expression.kind,
        ExprKind::Call { name, args, .. } if name == "leia" && args.is_empty()
    )
}
