use std::collections::VecDeque;

use potoo_gportugol_interpreter::{DataType, DiagnosticKind, InputPrompt, RuntimeIo, execute};

#[derive(Default)]
struct Io {
    inputs: VecDeque<String>,
    prompts: Vec<InputPrompt>,
    output: String,
}

impl RuntimeIo for Io {
    fn write(&mut self, text: &str) {
        self.output.push_str(text);
    }

    fn read_line(&mut self, prompt: &InputPrompt) -> Result<String, String> {
        self.prompts.push(prompt.clone());
        self.inputs
            .pop_front()
            .ok_or_else(|| "input closed".to_owned())
    }
}

#[test]
fn reads_using_the_assignment_type_and_source_location() {
    let mut io = Io {
        inputs: ["7".to_owned()].into(),
        ..Io::default()
    };

    execute(
        "algoritmo prompt; variáveis n: inteiro; fim-variáveis\n\
         início\n\
           n := leia();\n\
         fim",
        &mut io,
    )
    .expect("input should be read");

    assert_eq!(io.prompts[0].data_type, DataType::Integer);
    assert_eq!(io.prompts[0].source.line, 3);
}

#[test]
fn reads_real_decimal_exponents_from_the_numeric_prefix() {
    let mut io = Io {
        inputs: ["+1e2tail", "-2.5E-1junk", "1e+"].map(str::to_owned).into(),
        ..Io::default()
    };

    execute(
        "algoritmo expoentes; variáveis first, second, incomplete: real; fim-variáveis\n\
         início\n\
           first := leia(); second := leia(); incomplete := leia();\n\
           imprima(first, \"|\", second, \"|\", incomplete);\n\
         fim",
        &mut io,
    )
    .expect("real input should accept decimal exponent prefixes");

    assert_eq!(io.output, "100.00|-0.25|1.00\n");
}

#[test]
fn reports_host_input_errors_as_runtime_diagnostics() {
    let mut io = Io::default();
    let diagnostics = execute(
        "algoritmo sem_entrada; variáveis n: inteiro; fim-variáveis início n := leia(); fim",
        &mut io,
    )
    .expect_err("closed input should stop the program");

    assert_eq!(diagnostics[0].kind, DiagnosticKind::Runtime);
    assert!(diagnostics[0].message.contains("input closed"));
}

#[test]
fn composed_input_reports_source_index_and_local_offset() {
    struct SourceHost {
        prompt: Option<(usize, InputPrompt)>,
    }
    impl RuntimeIo for SourceHost {
        fn write(&mut self, _: &str) {}
        fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
            panic!("source-aware hook should be used")
        }
        fn read_line_with_source_and_timeout(
            &mut self,
            index: usize,
            prompt: &InputPrompt,
            _: std::time::Duration,
        ) -> Result<String, String> {
            self.prompt = Some((index, prompt.clone()));
            Ok("42".to_owned())
        }
    }
    let module = "função f(): inteiro\r\ninício\r\n retorne leia();\r\nfim";
    let mut host = SourceHost { prompt: None };
    potoo_gportugol_interpreter::execute_with_sources(
        "algoritmo teste; início imprima(f()); fim",
        &[module],
        &mut host,
    )
    .unwrap();
    let (index, prompt) = host.prompt.unwrap();
    assert_eq!(index, 1);
    assert_eq!(prompt.source.line, 3);
    assert_eq!(prompt.source.byte_offset, module.find("leia").unwrap());
}

#[test]
fn large_composed_sources_are_localized_without_executing_them() {
    let main = format!(
        "\u{feff}algoritmo teste; início {} fim",
        "imprima(1);".repeat(5000)
    );
    let options = potoo_gportugol_interpreter::ExecutionOptions {
        max_steps: 0,
        ..Default::default()
    };
    let errors = potoo_gportugol_interpreter::execute_with_sources_and_options(
        &main,
        &["\u{feff}função f(): inteiro\r\ninício\r\nretorne 1;\r\nfim"],
        &mut Io::default(),
        options,
    )
    .unwrap_err();
    assert!(errors[0].message.contains("step limit"));
}

#[test]
fn real_input_accepts_c_locale_special_and_hexadecimal_prefixes() {
    let mut io = Io {
        inputs: ["INFtail", "-NaN", "0x1p3", "-0x1.8p+2suffix", "0x.8p-1"]
            .map(str::to_owned)
            .into(),
        ..Io::default()
    };
    execute(
        "algoritmo teste; variáveis a,b,c,d,quinto: real; fim-variáveis\n\
         início a := leia(); b := leia(); c := leia(); d := leia(); quinto := leia();\n\
         imprima(a, \"|\", b, \"|\", c, \"|\", d, \"|\", quinto); fim",
        &mut io,
    )
    .expect("real input should accept C locale prefixes");
    assert_eq!(io.output, "inf|nan|8.00|-6.00|0.25\n");
}

#[test]
fn computed_real_to_integer_uses_the_formatted_prefix() {
    let mut io = Io::default();
    execute(
        "algoritmo teste; variáveis a,b,c,d,quinto,sexto: inteiro; r: real; fim-variáveis\n\
         início a := 3000000.0; b := 1000000.0 * 3.0;\n\
         r := 1000000.0 * 3.0; c := r; d := f_real();\n\
         quinto := -0.00001 * 1.0; sexto := 999999.0 + 0.0;\n\
         imprima(a, \"|\", b, \"|\", c, \"|\", d, \"|\", quinto, \"|\", sexto); fim\n\
         função f_real(): real início retorne 1000000.0 * 3.0; fim",
        &mut io,
    )
    .expect("computed real conversion should complete");
    assert_eq!(io.output, "3000000|3|3|3|-1|999999\n");
}

#[test]
fn text_only_hosts_escape_non_utf8_character_bytes() {
    let mut io = Io::default();
    execute(
        "algoritmo teste; início imprima('é' + 0, \"|\", 'é'); fim",
        &mut io,
    )
    .expect("text host should receive escaped bytes");
    assert_eq!(io.output, "-61|\\xc3\n");
}

#[test]
fn evaluates_simple_and_chained_binary_expressions_in_order() {
    let mut io = Io::default();
    execute(
        "algoritmo teste; início imprima(10 - 3 - 2, \"|\", 10 - (3 - 2)); fim",
        &mut io,
    )
    .unwrap();
    assert_eq!(io.output, "5|9\n");
}
