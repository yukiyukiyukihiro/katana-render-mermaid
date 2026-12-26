use super::verify_svg_root;

#[test]
fn rejects_invalid_svg_markup_with_context() {
    let result = verify_svg_root("syntax-error", "raw", "<svg");
    assert!(matches!(result, Err(message) if message.starts_with("raw SVG parse syntax-error:")));
}

#[test]
fn rejects_non_svg_document_roots_with_context() {
    let result = verify_svg_root("html-root", "processed", "<html></html>");
    assert_eq!(
        result,
        Err("processed document root is not SVG: html-root".to_string())
    );
}
