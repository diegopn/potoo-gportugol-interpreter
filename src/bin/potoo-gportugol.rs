use std::{
    fs,
    io::{self, BufRead, Write},
    process::ExitCode,
};

use potoo_gportugol_interpreter::RuntimeIo;

struct ConsoleIo {
    output: io::BufWriter<io::Stdout>,
    error: Option<io::Error>,
}

impl ConsoleIo {
    fn new() -> Self {
        Self {
            output: io::BufWriter::new(io::stdout()),
            error: None,
        }
    }

    fn flush_output(&mut self) -> io::Result<()> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        self.output.flush()
    }
}

impl RuntimeIo for ConsoleIo {
    fn write(&mut self, text: &str) {
        self.write_bytes(text.as_bytes());
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        if self.error.is_none() {
            self.error = self.output.write_all(bytes).err();
        }
    }

    fn read_line(
        &mut self,
        prompt: &potoo_gportugol_interpreter::InputPrompt,
    ) -> Result<String, String> {
        self.flush_output().map_err(|error| error.to_string())?;
        eprint!("input ({}:{}): ", prompt.source.line, prompt.source.column);
        read_console_line()
    }
}

fn read_console_line() -> Result<String, String> {
    let mut input = String::new();
    io::stdin()
        .lock()
        .read_line(&mut input)
        .map_err(|error| error.to_string())?;
    Ok(input.trim_end_matches(['\r', '\n']).to_owned())
}

fn main() -> ExitCode {
    let mut arguments = std::env::args_os();
    let program = arguments.next().unwrap_or_default();
    let Some(source_path) = arguments.next() else {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    };
    if arguments.next().is_some() {
        eprintln!(
            "Usage: {} <source-file>",
            std::path::Path::new(&program).display()
        );
        return ExitCode::FAILURE;
    }

    let source = match fs::read_to_string(&source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!(
                "cannot read {}: {error}",
                std::path::Path::new(&source_path).display()
            );
            return ExitCode::FAILURE;
        }
    };

    let mut console = ConsoleIo::new();
    let result = potoo_gportugol_interpreter::execute(&source, &mut console);
    if let Err(error) = console.flush_output() {
        eprintln!("output failed: {error}");
        return ExitCode::FAILURE;
    }
    match result {
        Ok(Some(code)) => std::process::exit(code as i32),
        Ok(None) => ExitCode::SUCCESS,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                eprintln!("{diagnostic}");
            }
            ExitCode::FAILURE
        }
    }
}
