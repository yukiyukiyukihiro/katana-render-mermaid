use super::answer;
use serde_json::{Value, json};

fn call(name: &str, args: Value) -> Value {
    answer(name, args.as_array().expect("callback arguments"))
}

#[test]
fn callback_values_and_missing_results_are_distinct() {
    let bounds = call(
        "__katanaTransformSvgBox",
        json!(["translate(2,4)", 1, 1, 12, 7]),
    );
    assert_eq!(
        bounds["value"],
        json!({"x":3.0,"y":5.0,"width":12.0,"height":7.0})
    );
    assert!(call("__katanaTransformSvgBox", json!(["scale(2)", 1]))["error"].is_string());
    assert_eq!(
        call("__katanaIsValidCssColor", json!(["#eee"]))["value"],
        true
    );
    let length = call("__katanaSvgPathLength", json!(["M0 0 L3 4"]));
    assert_eq!(length["value"].as_f64(), Some(5.0));
    assert_eq!(answer("missing", &[])["error"], "Unknown diagram callback");
    assert_eq!(answer("__katanaMeasureText", &[]), json!({}));
}

#[test]
fn text_segments_round_trip_through_the_host() {
    for name in ["__katanaMeasureText", "__katanaMeasureCanvasText"] {
        let plain = call(name, json!(["AB", "sans-serif"]));
        assert!(plain["value"].as_f64().is_some_and(|n| n > 0.0), "{plain}");
    }
    let canvas = "__katanaMeasureCanvasText";
    let parts = call(
        canvas,
        json!(["AB", "sans-serif", 16, 400, false, ["A", "B"]]),
    );
    assert!(parts["value"].as_f64().is_some_and(|n| n > 0.0));
    assert_eq!(
        call(canvas, json!(["AB", "sans-serif", 16, 400, false, ["A"]])),
        json!({})
    );
    let h = call("__katanaMeasureSvgFontXHeight", json!(["sans-serif", 16]));
    assert!(h.get("error").is_none(), "{h}");
    let fragments = "__katanaMeasureSvgFragmentLayout";
    assert_platform_fragments(fragments, ["A", "B"]);
    assert_platform_fragments(fragments, ["", "B"]);
    assert_bundled_fragments(fragments);
    let over_limit = call(fragments, json!([vec!["a"; 4097], "sans-serif", 16]));
    assert_eq!(over_limit, json!({"value":null}));
    assert!(call(fragments, json!([[false], "sans-serif", 16]))["error"].is_string());
}

fn assert_platform_fragments(fragments: &str, parts: [&str; 2]) {
    use katana_svg_engine::markdown::svg_rasterize::SvgRasterizeOps;
    const SIZE: f32 = 16.0;
    const REGULAR: u16 = 400;
    let measured = call(fragments, json!([parts, "sans-serif", SIZE]));
    /* WHY: 代替フォントでは分割できない場合もあるため、同じOSで直接計測した値と照合する。 */
    let direct = SvgRasterizeOps::measure_svg_fragment_layout(
        &parts.map(String::from),
        "sans-serif",
        SIZE,
        REGULAR,
        false,
    )
    .expect("system font measurement");
    match direct {
        Some(layout) => {
            let expected: Vec<_> = layout.advances.into_iter().map(f64::from).collect();
            assert_eq!(expected.len(), 2);
            assert_eq!(measured["value"]["advances"], json!(expected));
            assert_eq!(
                measured["value"]["advance"],
                f64::from(layout.metrics.advance)
            );
        }
        None => assert_eq!(measured, json!({"value":null})),
    }
}

fn assert_bundled_fragments(fragments: &str) {
    let bundled = call(fragments, json!([["A", "V"], "Noto Sans", 16]));
    let advances = bundled["value"]["advances"]
        .as_array()
        .expect("bundled font advances");
    assert_eq!(advances.len(), 2, "{bundled}");
    assert!(advances.iter().all(|v| v.as_f64().is_some_and(|n| n > 0.0)));
    assert!(
        bundled["value"]["advance"]
            .as_f64()
            .is_some_and(|n| n > 0.0)
    );
}
