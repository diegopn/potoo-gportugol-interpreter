use potoo_gportugol_interpreter::{EditorConstruct as C, editor_line, parse};

#[test]
fn inspects_nested_statements_and_function_scope() {
    let source = "algoritmo teste;\nvariáveis valor: inteiro; fim-variáveis\ninício\n  valor := 1;\n  se verdadeiro então\n    imprima(valor);\n  fim-se\nfim\nfunção dobrar(valor: inteiro): inteiro\ninício\n  retorne valor * 2;\nfim";
    let program = parse(source).expect("valid program");
    let declaration = editor_line(&program, source, 2).unwrap();
    assert_eq!(declaration.construct, C::VariableDeclaration);
    assert_eq!(declaration.variables[0].name, "valor");
    assert_eq!(
        editor_line(&program, source, 5).unwrap().construct,
        C::Decision
    );
    let output = editor_line(&program, source, 6).unwrap();
    assert_eq!(output.construct, C::Output);
    assert_eq!(output.call.unwrap().arguments, ["valor"]);
    assert_eq!(
        editor_line(&program, source, 9).unwrap().parameters[0].name,
        "valor"
    );
    assert_eq!(
        editor_line(&program, source, 11)
            .unwrap()
            .return_type
            .as_deref(),
        Some("inteiro")
    );
}
