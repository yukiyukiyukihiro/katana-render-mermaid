use super::{
    assert_bridge_metrics_match, fenced_mermaid_source, find_ishikawa_svg_call, svg_args_array,
    svg_italic_arg, svg_metric_args, svg_size_arg, svg_string_arg, svg_weight_arg,
};
use serde_json::{Value, json};

const FIXTURE: &str = "13-01-3";
const LABEL: &str = "図表品質";

fn assert_error<T>(result: Result<T, String>, expected: &str) {
    assert_eq!(result.err().as_deref(), Some(expected));
}

fn target_metrics() -> crate::markdown::svg_rasterize::SvgTextRunMetrics {
    crate::markdown::svg_rasterize::SvgTextRunMetrics {
        advance: 1.0,
        ascent: 2.0,
        descent: 1.0,
        layout_ascent: None,
        ink_bounds: None,
    }
}

#[test]
fn ishikawa_fence_and_call_absence_report_specific_errors() {
    assert_error(
        fenced_mermaid_source("flowchart LR\na-->b", FIXTURE),
        "13-01-3 fixture Mermaid source missing",
    );
    let result = super::super::helpers::MeasurementFixture {
        calls: Vec::new(),
        boxes: Vec::new(),
        c4_description_rows: Vec::new(),
        svg: String::new(),
        probes: Value::Null,
    };
    assert_error(
        find_ishikawa_svg_call(&result, FIXTURE, LABEL),
        "13-01-3 did not record SVG metrics for \"図表品質\"",
    );
}

#[test]
fn ishikawa_missing_svg_args_are_rejected() {
    assert_error(
        svg_args_array(&json!({}), FIXTURE, LABEL),
        "13-01-3 SVG args are missing for \"図表品質\"",
    );
    assert_error(
        svg_metric_args(&json!({"args": []}), FIXTURE, LABEL),
        "13-01-3 SVG text arg is missing for \"図表品質\"",
    );
}

#[test]
fn ishikawa_svg_string_arguments_are_rejected_individually() {
    let args = [json!(7), json!("family")];
    assert_error(
        svg_string_arg(&args, 0, FIXTURE, LABEL, "text"),
        "13-01-3 SVG text arg is missing for \"図表品質\"",
    );
    assert_error(
        svg_string_arg(&[json!("text")], 1, FIXTURE, LABEL, "family"),
        "13-01-3 SVG family arg is missing for \"図表品質\"",
    );
}

#[test]
fn ishikawa_svg_numeric_and_boolean_arguments_are_rejected() {
    let args = [json!("text"), json!("family")];
    assert_error(
        svg_size_arg(&args, FIXTURE, LABEL),
        "13-01-3 SVG size arg is invalid for \"図表品質\"",
    );
    assert_error(
        svg_weight_arg(
            &[json!("text"), json!("family"), json!(12.0)],
            FIXTURE,
            LABEL,
        ),
        "13-01-3 SVG weight arg is invalid for \"図表品質\"",
    );
    assert_error(
        svg_italic_arg(
            &[json!("text"), json!("family"), json!(12.0), json!(400)],
            FIXTURE,
            LABEL,
        ),
        "13-01-3 SVG italic arg is missing for \"図表品質\"",
    );
}

#[test]
fn ishikawa_metrics_require_each_bridge_element() {
    let cases = [
        (json!({}), "13-01-3 SVG advance is missing for \"図表品質\""),
        (
            json!({"advance": 1.0}),
            "13-01-3 SVG ascent is missing for \"図表品質\"",
        ),
        (
            json!({"advance": 1.0, "ascent": 2.0}),
            "13-01-3 SVG descent is missing for \"図表品質\"",
        ),
    ];
    for (metrics, expected) in cases {
        assert_error(
            assert_bridge_metrics_match(
                &json!({"metrics": metrics}),
                target_metrics(),
                FIXTURE,
                LABEL,
            ),
            expected,
        );
    }
}

#[test]
fn rejects_missing_metrics_object() {
    assert_error(
        assert_bridge_metrics_match(&json!({}), target_metrics(), FIXTURE, LABEL),
        "13-01-3 SVG metrics are missing for \"図表品質\"",
    );
}

#[test]
fn reports_font_measurement_failure_for_embedded_nul() {
    const REGULAR: u16 = 400;
    let result = super::audit_ishikawa_svg_metrics("A\0B", "Arial", 1.0, REGULAR, false);
    assert!(matches!(result, Err(message) if message.contains("SVG font metrics unavailable")));
}

#[test]
fn audit_error_preserves_json_parse_context() {
    let invalid: Result<Value, _> = serde_json::from_str("{");
    let result = invalid.map_err(super::audit_error_message);
    assert!(matches!(result, Err(message) if message.contains("line 1 column 1")));
}
