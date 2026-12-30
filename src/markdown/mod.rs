pub mod mermaid_renderer;
pub use katana_render_support::color_preset;

#[cfg(feature = "embedded-v8")]
pub(crate) mod diagram_runtime;
pub mod types;
pub use types::{DiagramBlock, DiagramKind, DiagramResult};

#[cfg(feature = "embedded-v8")]
pub use katana_diagram_bridge::diagram_js_runtime;
pub use katana_svg_engine::markdown::svg_rasterize;
pub(crate) mod runtime_asset_archive;
pub mod runtime_assets;
#[cfg(feature = "embedded-v8")]
pub(crate) mod runtime_resource_loader;
