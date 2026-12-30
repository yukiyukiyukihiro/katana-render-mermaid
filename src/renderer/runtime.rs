use crate::markdown::mermaid_renderer::{MERMAID_JS_CHECKSUM, MERMAID_JS_VERSION};
use katana_render_support::runtime::RuntimeDescriptor;

pub(crate) const MERMAID: RuntimeDescriptor = RuntimeDescriptor {
    name: "Mermaid.js",
    version: MERMAID_JS_VERSION,
    checksum: MERMAID_JS_CHECKSUM,
    profile_id: "katana-mermaid",
};
#[cfg(feature = "embedded-v8")]
pub(super) fn mermaid() -> RuntimeDescriptor {
    MERMAID
}
