use std::{
    fs,
    io::{BufRead, Write},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);

const CLI: &str = env!("CARGO_BIN_EXE_potoo-gportugol");

fn run(source: &str, input: &str) -> Output {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-gportugol-{process}-{unique}.gpt"));
    fs::write(&path, source).unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    fs::remove_file(path).unwrap();
    output
}

#[test]
fn runs_a_simple_source_file() {
    let output = run(
        "algoritmo exemplo; início imprima(\"Olá, G-Portugol!\"); fim",
        "",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Olá, G-Portugol!\n"
    );
}

#[test]
fn routes_terminal_input_and_output() {
    let output = run(
        "algoritmo exemplo; variáveis valor: inteiro; fim-variáveis início valor := leia(); imprima(valor); fim",
        "7\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("7"));
}

#[test]
fn flushes_output_before_waiting_for_terminal_input() {
    let unique = NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let process = std::process::id();
    let path = std::env::temp_dir().join(format!("potoo-gportugol-{process}-{unique}.gpt"));
    fs::write(
        &path,
        "algoritmo interativo; início imprima(\"ready\"); leia(); fim",
    )
    .unwrap();

    let mut child = Command::new(CLI)
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::sync_channel(1);
    let reader = std::thread::spawn(move || {
        let mut line = String::new();
        std::io::BufReader::new(stdout)
            .read_line(&mut line)
            .unwrap();
        let _ = sender.send(line);
    });

    let line = match receiver.recv_timeout(Duration::from_secs(5)) {
        Ok(line) => line,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&path);
            panic!("output was not flushed before input: {error}");
        }
    };
    assert_eq!(line, "ready\n");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"continue\n")
        .unwrap();
    let status = child.wait().unwrap();
    reader.join().unwrap();
    fs::remove_file(path).unwrap();
    assert!(status.success());
}

#[test]
fn reports_source_diagnostics_with_a_failure_status() {
    let output = run("@", "");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("1:1"));
}
