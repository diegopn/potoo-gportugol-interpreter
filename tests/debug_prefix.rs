use potoo_gportugol_interpreter::{complete_debug_prefix, parse};

#[test]
fn closes_only_safe_scopes_and_rechecks_the_result() {
    let prefix = "algoritmo teste;\ninício\n se verdadeiro então\n  imprima(\"antes\");";
    assert!(parse(prefix).is_err());
    let completed = complete_debug_prefix(prefix).expect("conditional and main can be closed");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}

#[test]
fn rejects_open_loops_routines_and_expressions() {
    for prefix in [
        "algoritmo teste; início enquanto verdadeiro faça imprima(\"x\");",
        "algoritmo teste; início para i de 1 até 2 faça imprima(\"x\");",
        "algoritmo teste; início repita imprima(\"x\");",
        "algoritmo teste; início fim função f(): inteiro início imprima(\"x\");",
        "algoritmo teste; início imprima(1 +",
        "algoritmo teste; início imprima(\"x\"); @",
    ] {
        assert!(complete_debug_prefix(prefix).is_none(), "{prefix}");
    }
}

#[test]
fn keeps_completed_loops_without_synthesizing_a_loop_end() {
    let prefix =
        "algoritmo teste; início enquanto falso faça imprima(\"x\"); fim-enquanto imprima(\"y\");";
    let completed = complete_debug_prefix(prefix).expect("completed loop is valid");
    assert!(completed.starts_with(prefix));
    assert!(parse(&completed).is_ok(), "{completed}");
}
