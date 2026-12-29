use potoo_gportugol_interpreter::{
    DiagnosticKind, ExecutionOptions, InputPrompt, RuntimeIo, execute, parse_with_options,
};
use std::process::Command;

#[derive(Default)]
struct Output(String);

impl RuntimeIo for Output {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }

    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".to_owned())
    }
}

fn on_host_stack(name: &str, stack_size: usize, work: impl FnOnce() + Send + 'static) {
    const CHILD: &str = "POTOO_EXPRESSION_LIMIT_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(
            status.success(),
            "expression processing terminated the host"
        );
        return;
    }

    std::thread::Builder::new()
        .stack_size(stack_size)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn flat_expressions_respect_limits_on_a_small_host_stack() {
    on_host_stack(
        "flat_expressions_respect_limits_on_a_small_host_stack",
        128 * 1024,
        || {
            let sum = vec!["1"; 128].join("+");
            let source = format!("algoritmo teste; início imprima({sum}); fim");
            let mut output = Output::default();
            execute(&source, &mut output).expect("a bounded expression should execute");
            assert_eq!(output.0, "128\n");

            let sum = vec!["1"; 10_000].join("+");
            let source = format!("algoritmo teste; início imprima({sum}); fim");
            let diagnostics = execute(&source, &mut Output::default()).unwrap_err();
            assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);
            assert!(diagnostics[0].message.contains("limit"));
        },
    );
}

#[test]
fn nested_expressions_respect_limits_on_a_host_stack() {
    on_host_stack(
        "nested_expressions_respect_limits_on_a_host_stack",
        1024 * 1024,
        || {
            let nested = format!("{}1{}", "(".repeat(1000), ")".repeat(1000));
            let source = format!("algoritmo teste; início imprima({nested}); fim");
            let diagnostics = execute(&source, &mut Output::default()).unwrap_err();
            assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);

            let mixed = format!("{}1{}", "1+(".repeat(60), ")".repeat(60));
            let source = format!("algoritmo teste; início imprima({mixed}); fim");
            let mut output = Output::default();
            execute(&source, &mut output).expect("bounded nesting should execute");
            assert_eq!(output.0, "61\n");
        },
    );
}

#[test]
fn mixed_expressions_respect_the_configured_depth() {
    let options = ExecutionOptions {
        max_parse_depth: 3,
        ..ExecutionOptions::default()
    };
    parse_with_options("algoritmo teste; início imprima(1 + 2 * 3); fim", options).unwrap();
    let diagnostics = parse_with_options(
        "algoritmo teste; início imprima(1 + 2 * 3 + 4); fim",
        options,
    )
    .unwrap_err();
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Syntax);
    assert!(diagnostics[0].message.contains("limit"));
}

#[test]
fn binary_chains_keep_precedence_associativity_and_evaluation_order() {
    let source = "algoritmo teste; início imprima(f(20) - f(5) - f(3) * f(2)); imprima(100 / 5 / 2); fim função f(n: inteiro): inteiro início imprima(n); retorne n; fim";
    let mut output = Output::default();
    execute(source, &mut output).unwrap();
    assert_eq!(output.0, "20\n5\n3\n2\n9\n10\n");
}

#[test]
fn binary_chain_errors_keep_the_failing_span() {
    let source = "algoritmo teste; início imprima(10 / 0 / 2); fim";
    let diagnostics = execute(source, &mut Output::default()).unwrap_err();
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Runtime);
    let span = diagnostics[0].span;
    assert_eq!(
        &source[span.start.byte_offset..span.end.byte_offset],
        "10 / 0"
    );

    for expression in ["leia() + 1 + 2", "1 + 2 + leia()"] {
        let source = format!("algoritmo teste; início imprima({expression}); fim");
        let diagnostics = execute(&source, &mut Output::default()).unwrap_err();
        assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
        assert!(diagnostics[0].message.contains("leia"));
    }
}
