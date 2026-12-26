use super::*;
use serde_json::{Value, json};

fn valid_actor_row(ordinal: usize, text: &str) -> Value {
    json!({
        "ordinal": ordinal,
        "node": {
            "text": text,
            "localName": "text",
            "parent": {"localName": "svg", "parentTagName": "g"}
        },
        "bbox": {"x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0}
    })
}

fn valid_actor_envelope(first: Value, second: Value) -> Value {
    json!({"svgTextBoxObservations": [first, second]})
}

fn actor_rejected(first: Value, second: Value) {
    let envelope = valid_actor_envelope(first, second);
    assert!(verify_actor_text_box_observations("actor", &["A"], &envelope).is_err());
}

#[test]
fn rejects_missing_zero_and_overflowing_font_callback_counts() {
    assert!(verify_font_callbacks("missing", &json!({})).is_err());
    assert!(verify_font_callbacks("svg", &json!({"fontMeasureCalls": 1})).is_err());
    assert!(
        verify_font_callbacks(
            "zero",
            &json!({"fontMeasureCalls": 0, "svgFontMetricCalls": 0})
        )
        .is_err()
    );
    assert!(
        verify_font_callbacks(
            "overflow",
            &json!({
                "fontMeasureCalls": u64::MAX,
                "svgFontMetricCalls": 1
            })
        )
        .is_err()
    );
}

#[test]
fn rejects_invalid_actor_observation_shapes_and_counts() {
    assert!(verify_actor_text_box_observations("missing", &["A"], &json!({})).is_err());
    actor_rejected(json!({}), valid_actor_row(1, "A"));
    actor_rejected(valid_actor_row(1, "A"), valid_actor_row(1, "A"));
    actor_rejected(valid_actor_row(0, "B"), valid_actor_row(1, "A"));
    actor_rejected(valid_actor_row(0, "A"), valid_actor_row(1, "B"));
    actor_rejected(
        json!({"ordinal": 0, "node": {"text": "A"}, "bbox": {}}),
        valid_actor_row(1, "A"),
    );
    let mut wrong_parent = valid_actor_row(0, "A");
    wrong_parent["node"]["localName"] = json!("path");
    actor_rejected(wrong_parent, valid_actor_row(1, "A"));
    let mut non_finite_bounds = valid_actor_row(0, "A");
    non_finite_bounds["bbox"]["width"] = json!("wide");
    actor_rejected(non_finite_bounds, valid_actor_row(1, "A"));
    let missing = json!({"svgTextBoxObservations": []});
    assert!(verify_actor_text_box_observations("count", &["A"], &missing).is_err());
}

#[test]
fn rejects_unbalanced_actor_measurements_with_correct_total() {
    let observations = ["A", "B", "A", "A"]
        .into_iter()
        .enumerate()
        .map(|(ordinal, text)| valid_actor_row(ordinal, text))
        .collect::<Vec<_>>();
    let envelope = json!({"svgTextBoxObservations": observations});
    assert_eq!(
        verify_actor_text_box_observations("sequence", &["A", "B"], &envelope),
        Err("actor label measurement count changed for A: sequence".to_string()),
    );
}

fn valid_metric_observation() -> SvgFontMetricObservation {
    const NORMAL_WEIGHT: u16 = 400;
    const ADVANCE: f64 = 8.0;
    const ASCENT: f64 = 12.0;
    const DESCENT: f64 = 4.0;
    SvgFontMetricObservation {
        ordinal: 0,
        args: (
            "A".to_owned(),
            "Arial".to_owned(),
            ASCENT + DESCENT,
            NORMAL_WEIGHT,
            false,
        ),
        metrics: SvgFontMetricResult {
            advance: ADVANCE,
            ascent: ASCENT,
            descent: DESCENT,
            layout_ascent: Some(ASCENT),
            ink_left: Some(0.0),
            ink_top: Some(-ASCENT),
            ink_right: Some(ADVANCE),
            ink_bottom: Some(DESCENT),
        },
    }
}

#[test]
fn rejects_invalid_metric_callback_arguments_and_values() {
    let mut ordinal = valid_metric_observation();
    ordinal.ordinal = 1;
    assert!(verify_svg_font_metric_observation("ordinal", 0, &ordinal).is_err());
    let mut size = valid_metric_observation();
    size.args.2 = f64::NAN;
    assert!(verify_svg_font_metric_observation("size", 0, &size).is_err());
    let mut non_finite = valid_metric_observation();
    non_finite.metrics.advance = f64::INFINITY;
    assert!(verify_svg_font_metric_observation("value", 0, &non_finite).is_err());
}

#[test]
fn rejects_negative_metric_dimensions() {
    let mut advance = valid_metric_observation();
    advance.metrics.advance = -1.0;
    assert!(verify_svg_font_metric_observation("advance", 0, &advance).is_err());
    let mut baseline = valid_metric_observation();
    baseline.metrics.ascent = -5.0;
    baseline.metrics.descent = 2.0;
    assert!(verify_svg_font_metric_observation("baseline", 0, &baseline).is_err());
    let mut layout = valid_metric_observation();
    layout.metrics.layout_ascent = Some(-1.0);
    assert!(verify_svg_font_metric_observation("layout", 0, &layout).is_err());
}

#[test]
fn rejects_incomplete_and_reversed_ink_bounds() {
    let mut incomplete = valid_metric_observation();
    incomplete.metrics.ink_bottom = None;
    assert!(verify_svg_font_metric_observation("incomplete", 0, &incomplete).is_err());
    let mut reversed = valid_metric_observation();
    reversed.metrics.ink_left = Some(reversed.metrics.advance);
    reversed.metrics.ink_right = Some(2.0);
    assert!(verify_svg_font_metric_observation("reversed", 0, &reversed).is_err());
}

#[test]
fn optional_metric_deserialization_preserves_finite_values_and_rejects_non_finite() {
    type Number = serde::de::value::F64Deserializer<serde::de::value::Error>;
    assert_eq!(
        deserialize_finite_optional(Number::new(1.0)).ok(),
        Some(Some(1.0))
    );
    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let result = deserialize_finite_optional(Number::new(invalid));
        assert_eq!(
            result.err().map(|error| error.to_string()).as_deref(),
            Some("metric value is not finite")
        );
    }
}
