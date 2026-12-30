use katana_diagram_bridge::host::{DiagramHost, FontMeasureRequest};
use serde_json::{Value, json};

pub(super) const NAMES: &[&str] = &[
    "__katanaMeasureText",
    "__katanaMeasureCanvasText",
    "__katanaMeasureSvgTextMetrics",
    "__katanaMeasureSvgFontXHeight",
    "__katanaMeasureSvgFragmentLayout",
    "__katanaTransformSvgBox",
    "__katanaSvgPathLength",
    "__katanaIsValidCssColor",
    #[cfg(target_os = "macos")]
    "__katanaSvgPathBounds",
];

pub(super) fn answer(name: &str, args: &[Value]) -> Value {
    match dispatch(name, args) {
        Ok(Some(value)) => json!({"value":value}),
        Ok(None) => json!({}),
        Err(error) => json!({"error":error}),
    }
}

const RECT_ARGS: [usize; 4] = [1, 2, 3, 4];
const FONT_SIZE: f64 = 16.0;
const FONT_WEIGHT: f64 = 400.0;
const ITALIC_OFFSET: usize = 3;
const SEGMENTS_ARG: usize = 5;
type Reply = Result<Option<Value>, String>;

fn dispatch(name: &str, args: &[Value]) -> Reply {
    let first = args.first().and_then(Value::as_str);
    match name {
        "__katanaSvgPathLength" => Ok(Some(json!(DiagramHost::path_length(
            first.unwrap_or_default()
        )))),
        "__katanaTransformSvgBox" => {
            let bounds = RECT_ARGS.map(|i| args.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN));
            DiagramHost::transformed_box(first.unwrap_or_default(), bounds)
                .map(rect)
                .map(Some)
        }
        "__katanaIsValidCssColor" => Ok(Some(json!(DiagramHost::is_valid_canvas_color(
            first.unwrap_or_default()
        )))),
        #[cfg(target_os = "macos")]
        "__katanaSvgPathBounds" => Ok(Some(
            DiagramHost::path_bounds(first.unwrap_or_default())?.map_or(Value::Null, rect),
        )),
        _ => measure(name, args),
    }
}
fn measure(name: &str, args: &[Value]) -> Reply {
    match name {
        "__katanaMeasureText" => Ok(font(args, 1, false)
            .and_then(|f| f.css_width())
            .map(Value::from)),
        "__katanaMeasureCanvasText" => Ok(canvas(args).map(Value::from)),
        "__katanaMeasureSvgTextMetrics" => {
            let request = font(args, 1, true).ok_or("Invalid SVG font metric request")?;
            Ok(Some(metrics(request.svg_metrics()?)))
        }
        "__katanaMeasureSvgFontXHeight" => {
            let request = font(args, 0, false).ok_or("Invalid SVG font x-height request")?;
            Ok(request.x_height()?.map(|x| Value::from(f64::from(x))))
        }
        "__katanaMeasureSvgFragmentLayout" => fragments(args),
        _ => Err("Unknown diagram callback".into()),
    }
}

fn rect(bounds: katana_diagram_bridge::host::TransformedBox) -> Value {
    json!({"x":bounds.x,"y":bounds.y,"width":bounds.width,"height":bounds.height})
}

fn font(args: &[Value], family: usize, allow_zero: bool) -> Option<FontMeasureRequest> {
    let num = |i: usize, default| args.get(i).map_or(Some(default), Value::as_f64);
    Some(FontMeasureRequest {
        family: args.get(family)?.as_str()?.into(),
        size: FontMeasureRequest::font_size(num(family + 1, FONT_SIZE)?, allow_zero)?,
        weight: FontMeasureRequest::font_weight(num(family + 2, FONT_WEIGHT)?)?,
        italic: args
            .get(family + ITALIC_OFFSET)
            .and_then(Value::as_bool)
            .unwrap_or(false),
        text: args
            .first()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
    })
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|v| v.as_str().map(str::to_owned))
        .collect()
}

fn canvas(args: &[Value]) -> Option<f64> {
    let f = font(args, 1, false)?;
    match args.get(SEGMENTS_ARG) {
        Some(parts) => f.canvas_width(Some(&strings(parts)?)),
        None => f.canvas_width(None),
    }
}

fn metrics(m: katana_svg_engine::markdown::svg_rasterize::SvgTextRunMetrics) -> Value {
    Value::Object(
        FontMeasureRequest::metric_properties(m)
            .map(|(k, v)| (k.to_owned(), Value::from(v)))
            .collect(),
    )
}

fn fragments(args: &[Value]) -> Reply {
    let f = font(args, 1, false).ok_or("Invalid SVG fragment request")?;
    let fragments = args
        .first()
        .and_then(strings)
        .ok_or("Invalid SVG fragment request")?;
    let Some(layout) = f.fragment_layout(&fragments)? else {
        return Ok(Some(Value::Null));
    };
    let mut result = metrics(layout.metrics);
    result["advances"] = Value::Array(
        layout
            .advances
            .iter()
            .map(|v| Value::from(f64::from(*v)))
            .collect(),
    );
    Ok(Some(result))
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
