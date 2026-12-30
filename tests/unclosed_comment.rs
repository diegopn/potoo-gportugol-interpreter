use potoo_gportugol_interpreter::unclosed_block_comment;

#[test]
fn reports_only_comments_recognized_by_the_lexer() {
    for source in [
        "algoritmo teste; início // /* não é comentário",
        "algoritmo teste; início imprima(\"/* texto */\"); fim",
        "algoritmo teste; início /* fechado */ fim",
    ] {
        assert_eq!(unclosed_block_comment(source), None, "{source}");
    }
    let source = "\u{feff}algoritmo teste;\r\ninício /* ação";
    let span = unclosed_block_comment(source).unwrap();
    assert_eq!((span.start.line, span.start.column), (2, 8));
    assert_eq!(
        &source[span.start.byte_offset..span.end.byte_offset],
        "/* ação"
    );
}

#[test]
fn open_comments_do_not_hide_syntax_errors_and_masked_accents() {
    use potoo_gportugol_interpreter::{DiagnosticKind, lex, parse_for_editor};

    let source = "algoritmo teste; início imprima(; /* aberto";
    assert!(lex(source).is_err());
    assert!(unclosed_block_comment(source).is_some());
    assert!(
        parse_for_editor(source)
            .unwrap_err()
            .iter()
            .any(|d| d.kind == DiagnosticKind::Syntax)
    );

    let masked = "algoritmo teste; início\n  imprima(\u{00a0}\u{00a0});\nfim";
    assert!(lex(masked).is_err());
    assert!(parse_for_editor(masked).is_ok());
}
