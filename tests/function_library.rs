use potoo_gportugol_interpreter::is_function_library;

#[test]
fn recognizes_function_files_before_later_errors() {
    assert!(is_function_library(
        "\u{feff}/* ação */\r\nfunção teste() @"
    ));
    assert!(!is_function_library("// função teste()\nalgoritmo teste;"));
    assert!(!is_function_library("\"função\""));
    assert!(!is_function_library("@ função teste()"));
}
