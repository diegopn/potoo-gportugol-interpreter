use potoo_gportugol_interpreter::editor_output_line_break;

#[test]
fn identifies_native_output_commands() {
    assert_eq!(editor_output_line_break("imprima"), Some(true));
    assert_eq!(editor_output_line_break("IMPRIMA"), None);
    assert_eq!(editor_output_line_break("leia"), None);
}
