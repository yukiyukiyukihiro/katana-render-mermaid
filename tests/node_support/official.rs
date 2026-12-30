use super::{Result, hex};
use katana_svg_engine::markdown::svg_rasterize::{RasterizedSvg, SvgRasterizeOps};
use serde_json::{Value, json};
use std::path::Path;

// 余白の差も残すため拡縮せず、左上をそろえて片側にしかない画素も差として数える。
fn changed(left: &RasterizedSvg, right: &RasterizedSvg) -> u64 {
    let width = left.width.min(right.width);
    let shared = u64::from(width) * u64::from(left.height.min(right.height));
    let area = |v: &RasterizedSvg| u64::from(v.width) * u64::from(v.height);
    let mut count = area(left) + area(right) - 2 * shared;
    let rows = left
        .rgba
        .chunks_exact(left.width as usize * 4)
        .zip(right.rgba.chunks_exact(right.width as usize * 4));
    for (a, b) in rows {
        count += a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .filter(|(l, r)| l != r)
            .count() as u64;
    }
    count
}

pub(super) fn digest(bitmap: &RasterizedSvg) -> Result<String> {
    let digest = hex(&bitmap.rgba)?;
    Ok(format!("{}x{}:{digest}", bitmap.width, bitmap.height))
}

pub(super) fn compare(
    fixture: &Path,
    native: Option<&RasterizedSvg>,
    node: Option<&RasterizedSvg>,
) -> Result<Value> {
    let path = fixture
        .parent()
        .ok_or("fixture directory")?
        .join("official-dark")
        .join(fixture.file_name().ok_or("fixture filename")?)
        .with_extension("svg");
    if fixture.file_stem().is_some_and(|s| s == "29-empty") {
        assert!(!path.try_exists()? && native.is_none() && node.is_none());
        return Ok(Value::Null);
    }
    let source = std::fs::read_to_string(&path)?;
    let reference = rasterize_reference(&source)?;
    let v8_diff = changed(&reference, native.ok_or("empty V8 result")?);
    let node_diff = changed(&reference, node.ok_or("empty Node.js result")?);
    assert_eq!(v8_diff, node_diff, "{}", path.display());
    Ok(json!({
        "svg_sha256":hex(source.as_bytes())?,
        "raster":digest(&reference)?,
        "v8_changed_pixels":v8_diff,
        "node_changed_pixels":node_diff,
    }))
}

#[test]
fn unequal_sizes_compare_each_scanline_and_count_unshared_pixels() {
    let image = |width: u32, height: u32| RasterizedSvg {
        width,
        height,
        display_width: width as f32,
        display_height: height as f32,
        rgba: vec![0; width as usize * height as usize * 4],
    };
    let mut wide = image(3, 2);
    let tall = image(2, 3);
    assert_eq!(changed(&wide, &wide), 0);
    assert_eq!(changed(&wide, &tall), 4);
    wide.rgba[12] = 1;
    assert_eq!(changed(&tall, &wide), 5);
    wide.rgba[8] = 1;
    assert_eq!(changed(&wide, &tall), 5);
}

fn rasterize_reference(source: &str) -> Result<RasterizedSvg> {
    // HTML内のSVGではブラウザがxlinkを解決する。原本の照合は常に受け取ったバイト列で行う。
    let xml;
    let input = if source.contains(" xlink:href=")
        && let Some(root) = source.strip_prefix("<svg ")
        && let Some((attributes, _)) = root.split_once('>')
        && !attributes.contains("xmlns:xlink=")
    {
        xml = format!(r#"<svg xmlns:xlink="http://www.w3.org/1999/xlink" {root}"#);
        &xml
    } else {
        source
    };
    Ok(SvgRasterizeOps::rasterize_svg(input, 1.0)?)
}

#[test]
fn kanban_links_use_the_inline_svg_namespace() -> Result<()> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mermaid");
    for file in [
        "en/official-dark/14-02-kanban-full.svg",
        "ja/official-dark/14-02-kanban.svg",
    ] {
        let source = std::fs::read_to_string(fixtures.join(file))?;
        let reference = rasterize_reference(&source)?;
        assert!(reference.width > 0 && reference.height > 0);
        assert!(reference.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    }
    Ok(())
}
