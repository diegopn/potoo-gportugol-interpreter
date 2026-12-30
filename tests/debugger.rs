use std::collections::VecDeque;

use potoo_gportugol_interpreter::{
    ControlAction, DiagnosticKind, ExecutionEvent, InputPrompt, PauseReason, RuntimeIo, execute,
    execute_with_sources,
};

#[derive(Default)]
struct Io {
    output: String,
    debugging: bool,
    actions: VecDeque<ControlAction>,
    events: Vec<ExecutionEvent>,
}

impl RuntimeIo for Io {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _prompt: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".to_owned())
    }

    fn is_debugging(&self) -> bool {
        self.debugging
    }

    fn on_execution_event(&mut self, event: &ExecutionEvent) -> Result<ControlAction, String> {
        self.events.push(event.clone());
        Ok(self.actions.pop_front().unwrap_or(ControlAction::Continue))
    }
}

#[test]
fn debugger_reports_visible_variables() {
    let mut io = Io {
        debugging: true,
        ..Io::default()
    };
    let source = "algoritmo depura;\n\
      variáveis total: inteiro; fim-variáveis\n\
      início\n\
        total := 7;\n\
        imprima(total);\n\
      fim";

    execute(source, &mut io).expect("debugger callbacks should not change execution");

    assert_eq!(io.events.len(), 2);
    assert_eq!(io.events[0].location.line, 4);
    assert_eq!(io.events[0].variables[0].name, "total");
    assert_eq!(io.events[0].variables[0].value, "0");
    assert_eq!(io.events[1].location.line, 5);
    assert_eq!(io.events[1].variables[0].value, "7");
}

#[test]
fn debugger_reports_local_variables_and_shadows_globals() {
    let mut io = Io {
        debugging: true,
        ..Io::default()
    };
    let source = "algoritmo sombras;\n\
      variáveis valor: inteiro; fim-variáveis\n\
      início\n\
        valor := 1;\n\
        chama();\n\
      fim\n\
      função chama()\n\
        valor: inteiro;\n\
      início\n\
        valor := 9;\n\
        imprima(valor);\n\
      fim";

    execute(source, &mut io).expect("the debugger should include function-local values");

    assert_eq!(io.output, "9\n");
    assert_eq!(io.events[2].location.line, 10);
    assert_eq!(io.events[2].variables.len(), 1);
    assert_eq!(io.events[2].variables[0].name, "valor");
    assert_eq!(io.events[2].variables[0].value, "0");
    assert_eq!(io.events[3].variables[0].value, "9");
}

#[test]
fn debugger_reports_globals_and_only_the_active_local_frame() {
    let mut io = Io {
        debugging: true,
        ..Io::default()
    };
    let source = "algoritmo frames;\n\
      variáveis global_value: inteiro; fim-variáveis\n\
      início\n\
        chama_outer();\n\
      fim\n\
      função chama_outer(): inteiro\n\
        caller_value: inteiro;\n\
      início\n\
        caller_value := 1;\n\
        chama_inner();\n\
        retorne 0;\n\
      fim\n\
      função chama_inner(): inteiro\n\
        inner_value: inteiro;\n\
      início\n\
        inner_value := 2;\n\
        imprima(inner_value);\n\
        retorne inner_value;\n\
      fim";

    execute(source, &mut io).expect("nested calls should run under the debugger");

    let event = io
        .events
        .iter()
        .find(|event| event.location.line == 17)
        .expect("the inner print should produce a debugger event");
    let names = event
        .variables
        .iter()
        .map(|variable| variable.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["global_value", "inner_value"]);
}

#[test]
fn step_continue_and_stop_control_execution() {
    let mut io = Io {
        debugging: true,
        actions: [
            ControlAction::Step,
            ControlAction::Continue,
            ControlAction::Stop,
        ]
        .into(),
        ..Io::default()
    };
    let source = "algoritmo controle;\n\
      variáveis valor: inteiro; fim-variáveis\n\
      início\n\
        valor := 1;\n\
        imprima(valor);\n\
        valor := 2;\n\
        imprima(valor);\n\
      fim";

    execute(source, &mut io).expect("stopping from the debugger should end execution cleanly");

    assert_eq!(io.output, "1\n");
    assert_eq!(io.events.len(), 3);
    assert_eq!(io.events[0].pause_reason, Some(PauseReason::Debugger));
    assert_eq!(io.events[1].pause_reason, Some(PauseReason::Step));
    assert_eq!(io.events[2].pause_reason, Some(PauseReason::Debugger));
}

#[derive(Default)]
struct SourceIo {
    output: String,
    actions: VecDeque<ControlAction>,
    events: Vec<(usize, ExecutionEvent)>,
}

impl RuntimeIo for SourceIo {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, _prompt: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".to_owned())
    }

    fn is_debugging(&self) -> bool {
        true
    }

    fn on_execution_event_with_source(
        &mut self,
        source_index: usize,
        event: &ExecutionEvent,
    ) -> Result<ControlAction, String> {
        self.events.push((source_index, event.clone()));
        Ok(self.actions.pop_front().unwrap_or(ControlAction::Continue))
    }
}

#[test]
fn composed_debugger_tracks_nested_recursive_calls_and_returns() {
    let main = "algoritmo fontes;\n\
      variáveis total: inteiro; fim-variáveis\n\
      início\n\
        total := externa(2);\n\
        imprima(total);\n\
      fim";
    let module = "função externa(n: inteiro): inteiro\n\
      início\n\
      // chamada de outra função\n\
        retorne interna(n);\n\
      fim\n\
      função interna(n: inteiro): inteiro\n\
      início\n\
        se n <= 0 então retorne 0; senão retorne 1 + interna(n - 1); fim-se\n\
      fim";
    let mut io = SourceIo::default();
    execute_with_sources(main, &[module], &mut io).expect("composed program should run");
    assert_eq!(io.output, "2\n");
    let positions = io
        .events
        .iter()
        .map(|(source, event)| (*source, event.location.line))
        .collect::<Vec<_>>();
    assert_eq!(
        positions,
        [
            (0, 4),
            (1, 4),
            (1, 8),
            (1, 8),
            (1, 8),
            (1, 8),
            (1, 8),
            (1, 8),
            (0, 5)
        ]
    );
    for (source, event) in &io.events {
        let text = if *source == 0 { main } else { module };
        assert!(text.is_char_boundary(event.location.byte_offset));
        assert_eq!(
            text[..event.location.byte_offset]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1,
            event.location.line
        );
    }
    let values = io
        .events
        .iter()
        .filter(|(source, event)| *source == 1 && event.location.line == 8)
        .map(|(_, event)| {
            event
                .variables
                .iter()
                .find(|variable| variable.name == "n")
                .unwrap()
                .value
                .as_str()
        })
        .collect::<Vec<_>>();
    assert!(values.contains(&"2") && values.contains(&"1") && values.contains(&"0"));
    assert_eq!(io.events.last().unwrap().1.variables[0].value, "2");
}

#[test]
fn composed_debugger_controls_and_reports_module_diagnostics() {
    let main = "algoritmo fontes; início externa(); imprima(9); fim";
    let module = "função externa() início interna(); fim\nfunção interna() início imprima(1); fim";
    let mut io = SourceIo {
        actions: [
            ControlAction::Step,
            ControlAction::Continue,
            ControlAction::Stop,
        ]
        .into(),
        ..SourceIo::default()
    };
    execute_with_sources(main, &[module], &mut io).expect("stop is a clean termination");
    assert_eq!(io.output, "");
    assert_eq!(
        io.events
            .iter()
            .map(|(source, _)| *source)
            .collect::<Vec<_>>(),
        [0, 1, 1]
    );
    assert_eq!(io.events[1].1.pause_reason, Some(PauseReason::Step));
    assert_eq!(io.events[2].1.pause_reason, Some(PauseReason::Debugger));

    let diagnostics = execute_with_sources(
        main,
        &["função externa() início imprima(unknown); fim"],
        &mut io,
    )
    .expect_err("module type errors must be reported");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Type);
    assert!(diagnostics[0].message.contains("source 2"));
    assert_eq!(diagnostics[0].span.start.line, 1);
}

#[test]
fn composed_debugger_maps_each_additional_source_and_runtime_errors() {
    let main = "algoritmo fontes; início externa(); imprima(9); fim";
    let outer = "função externa() início interna(); fim";
    let inner = "\u{feff}função interna() início imprima(1 / 0); fim";
    let mut io = SourceIo::default();
    let diagnostics = execute_with_sources(main, &[outer, inner], &mut io)
        .expect_err("division by zero must fail");
    assert_eq!(
        io.events
            .iter()
            .map(|(source, _)| *source)
            .collect::<Vec<_>>(),
        [0, 1, 2]
    );
    let location = io.events[2].1.location;
    assert!(inner[location.byte_offset..].starts_with("imprima"));
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Runtime);
    assert!(diagnostics[0].message.contains("source 3"));
    assert!(inner.is_char_boundary(diagnostics[0].span.start.byte_offset));
}
