use potoo_gportugol_interpreter::statement_range;

#[test]
fn selects_native_statements_without_splitting_literals_or_comments() {
    let source = "escreva(\"ação; (\"); /* comentário */ @; escreva(2);\n";
    let at = source.chars().position(|c| c == '@').unwrap() + 1;
    let range = statement_range(source, 1, at).expect("statement");
    assert_eq!(&source[range], "@;");
}

#[test]
fn handles_multiline_and_unicode_coordinates() {
    let source = "escreva(\n  \"ação; (\",\n  @\n);\nescreva(2);";
    let range = statement_range(source, 3, 3).expect("multiline statement");
    assert_eq!(&source[range], "escreva(\n  \"ação; (\",\n  @\n);");
    assert!(statement_range(source, 0, 1).is_none());
    assert!(statement_range(source, 1, 999).is_none());
}

#[test]
fn refuses_unclosed_delimiters() {
    assert!(statement_range("escreva(1;", 1, 1).is_none());
}
