use potoo_gportugol_interpreter::constant_conditions;

#[test]
fn reports_only_direct_boolean_conditions_at_the_literal() {
    let source = "algoritmo aula;\ninício\n se verdadeiro então\n  imprima(1);\n fim-se\n se 1 = 1 então\n  imprima(2);\n fim-se\n se falso então\n  imprima(3);\n fim-se\nfim";
    let conditions = constant_conditions(source);
    assert_eq!(conditions.len(), 2, "{conditions:?}");
    assert!(conditions[0].value);
    assert!(!conditions[1].value);
    for condition in conditions {
        let line = source.lines().nth(condition.line - 1).unwrap();
        let tail: String = line.chars().skip(condition.column - 1).collect();
        let literal = tail
            .split(|c: char| !c.is_alphabetic())
            .next()
            .unwrap()
            .to_lowercase();
        assert!(
            matches!(
                literal.as_str(),
                "verdadeiro" | "falso" | "verdadero" | "true" | "false"
            ),
            "{tail}"
        );
    }
    assert!(constant_conditions("si verdadero").is_empty());
}
