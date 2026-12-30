use potoo_gportugol_interpreter::editor_declared_identifiers;

#[test]
fn completion_uses_parsed_declarations_and_omits_incomplete_names() {
    let complete = "algoritmo teste;\nvariáveis\n  a, b: inteiro;\nfim-variáveis\ninício\nfim\nfunção soma(x: inteiro, y: inteiro): inteiro\ninício\n retorne x + y;\nfim";
    assert_eq!(
        editor_declared_identifiers(complete),
        ["a", "b", "soma", "x", "y"]
    );
    let incomplete = "algoritmo teste;\nvariáveis\n  a, b: inteiro;\n  quebrado:";
    assert_eq!(editor_declared_identifiers(incomplete), ["a", "b"]);
    let comments = "algoritmo teste;\ninício\n imprima(\"inteiro falso\"); // inteiro outro\nfim";
    assert!(editor_declared_identifiers(comments).is_empty());
}
