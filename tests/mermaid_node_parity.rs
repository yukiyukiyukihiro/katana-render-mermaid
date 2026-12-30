use katana_render_mermaid::markdown::color_preset::DiagramColorPreset;
use katana_render_mermaid::renderer::{RenderThemeMode, RenderThemeSnapshot};
use katana_render_mermaid::{
    NodeMermaidRenderer, RenderInput, RenderOutput, Renderer, RuntimePathResolver,
    renderer::DiagramKind,
};
use katana_svg_engine::markdown::svg_rasterize::{RasterizedSvg, SvgRasterizeOps};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[path = "../src/bin/mermaid/diagram_source.rs"]
mod diagram_source;
#[path = "node_support/metrics.rs"]
mod metrics;
mod node_support;
#[path = "node_support/official.rs"]
mod official;
#[path = "node_support/report.rs"]
mod report;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn fixtures(lang: &str) -> Result<Vec<PathBuf>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(lang);
    let mut files = std::fs::read_dir(folder)?
        .map(|e| e.map(|item| item.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.retain(|f| f.extension().is_some_and(|ext| ext == "md"));
    files.sort();
    assert!(!files.is_empty(), "missing {lang} fixtures");
    Ok(files)
}

fn hex(bytes: &[u8]) -> Result<String> {
    use std::fmt::Write;
    let mut printed = String::new();
    for byte in Sha256::digest(bytes) {
        write!(printed, "{byte:02x}")?;
    }
    Ok(printed)
}

fn raster(output: &RenderOutput) -> Result<Option<RasterizedSvg>> {
    if output.svg.is_empty() {
        return Ok(None);
    }
    Ok(Some(SvgRasterizeOps::rasterize_svg(&output.svg, 1.0)?))
}

fn pixels(bitmap: Option<&RasterizedSvg>) -> Result<String> {
    Ok(bitmap
        .map(official::digest)
        .transpose()?
        .unwrap_or_default())
}

fn run(renderer: &dyn Renderer, input: &RenderInput) -> Result<(RenderOutput, u128)> {
    let start = Instant::now();
    let out = renderer.render(input)?;
    Ok((out, start.elapsed().as_micros()))
}

fn compare(v8: &dyn Renderer, node: &dyn Renderer, path: &Path) -> Result<serde_json::Value> {
    let text = std::fs::read_to_string(path)?;
    let source = diagram_source::MermaidMarkdownOps::extract(text);
    let digest = hex(source.as_bytes())?;
    let input = RenderInput {
        kind: DiagramKind::Mermaid,
        source,
        config: Default::default(),
        context: Default::default(),
        policy: Default::default(),
    };
    let (native, v8_us) = run(v8, &input)?;
    let (external, node_us) = run(node, &input)?;
    let (repaint, repaint_us) = run(node, &input)?;
    let native_image = raster(&native)?;
    let external_image = raster(&external)?;
    let reference = official::compare(path, native_image.as_ref(), external_image.as_ref())?;
    let native_pixels = pixels(native_image.as_ref())?;
    let node_pixels = pixels(external_image.as_ref())?;
    let exact = native_pixels == node_pixels
        && native.width == external.width
        && native.height == external.height
        && native.view_box == external.view_box
        && native.diagnostics.errors == external.diagnostics.errors
        && native.diagnostics.warnings == external.diagnostics.warnings
        && external.diagnostics.errors == repaint.diagnostics.errors
        && external.diagnostics.warnings == repaint.diagnostics.warnings
        && external.cache_fingerprint == repaint.cache_fingerprint
        && external.view_box == repaint.view_box
        && (external.width, external.height) == (repaint.width, repaint.height)
        && node_pixels == pixels(raster(&repaint)?.as_ref())?;
    let file = path.strip_prefix(env!("CARGO_MANIFEST_DIR"))?;
    let row = serde_json::json!({"file":file,"input":digest,"profile":external.profile,"runtime":external.runtime,"v8_us":v8_us,"node_us":node_us,"repaint_us":repaint_us,"native":native_pixels,"node":node_pixels,"exact":exact,"official_dark":reference});
    println!("{row}");
    Ok(row)
}

#[test]
fn compare_official_inputs() -> Result<()> {
    let (_, v8) = RuntimePathResolver::resolve_renderer(DiagramKind::Mermaid, None, None)?;
    let node = NodeMermaidRenderer::new(node_support::executable(), Duration::from_secs(30))?;
    let mut failures = Vec::new();
    let mut rows = Vec::new();
    for path in fixtures("en")?.into_iter().chain(fixtures("ja")?) {
        match compare(&*v8, &node, &path) {
            Ok(row) => {
                if row["exact"] != true {
                    failures.push(format!("{} differs", path.display()));
                }
                rows.push(row);
            }
            Err(err) => failures.push(format!("{}: {err}", path.display())),
        }
    }
    report::write("parity", &rows)?;
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(rows.iter().filter(|r| r["node"] != "").count(), 117);
    assert_eq!(rows.len(), 119);
    Ok(())
}

fn theme_snapshot(mode: RenderThemeMode) -> RenderThemeSnapshot {
    let preset = match mode {
        RenderThemeMode::Light => DiagramColorPreset::light(),
        RenderThemeMode::Dark => DiagramColorPreset::dark(),
    };
    RenderThemeSnapshot {
        mode,
        background: preset.background.to_string(),
        text: preset.text.to_string(),
        fill: preset.fill.to_string(),
        stroke: preset.stroke.to_string(),
        arrow: preset.arrow.to_string(),
        drawio_label_color: preset.drawio_label_color.to_string(),
        mermaid_theme: preset.mermaid_theme.to_string(),
        plantuml_class_bg: preset.plantuml_class_bg.to_string(),
        plantuml_note_bg: preset.plantuml_note_bg.to_string(),
        plantuml_note_text: preset.plantuml_note_text.to_string(),
        syntax_theme_dark: preset.syntax_theme_dark.to_string(),
        syntax_theme_light: preset.syntax_theme_light.to_string(),
        preview_text: preset.preview_text.to_string(),
    }
}

#[test]
fn theme_switch_preserves_each_layout() -> Result<()> {
    let (_, v8) = RuntimePathResolver::resolve_renderer(DiagramKind::Mermaid, None, None)?;
    let node = NodeMermaidRenderer::new(node_support::executable(), Duration::from_secs(30))?;
    let mut input = RenderInput {
        kind: DiagramKind::Mermaid,
        source: "graph TD; A[東京] --> B[Node]".to_owned(),
        config: Default::default(),
        context: Default::default(),
        policy: Default::default(),
    };
    let mut seen = Vec::new();
    for mode in [
        RenderThemeMode::Light,
        RenderThemeMode::Dark,
        RenderThemeMode::Light,
    ] {
        input.context.theme = Some(theme_snapshot(mode));
        let rendered = node.render(&input)?;
        let actual = pixels(raster(&rendered)?.as_ref())?;
        assert_eq!(actual, pixels(raster(&v8.render(&input)?)?.as_ref())?);
        seen.push((rendered.cache_fingerprint, actual));
    }
    assert_ne!(seen[0].0, seen[1].0);
    assert_ne!(seen[0].1, seen[1].1);
    assert_eq!(seen[0], seen[2]);
    Ok(())
}
