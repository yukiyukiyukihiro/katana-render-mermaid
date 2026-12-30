mod bridge;
mod process;
mod protocol;
mod worker;

use super::{MermaidRenderOps, js_runtime::MermaidRenderRequest};
use crate::markdown::{DiagramResult, color_preset::DiagramColorPreset};
use crate::renderer::{DiagramKind, RenderError, RenderInput, RenderOutput, Renderer, runtime};
use katana_render_support::{fingerprint::CacheFingerprintOps, output::RenderOutputFactory};
use process::Deadline;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError, atomic::AtomicBool};
use std::time::Duration;
use worker::Worker;

const CACHE_BYTES: u64 = 16 * 1024 * 1024;
const CHECKSUMS: &str = include_str!("../diagram_runtime/generated/runtime-bundles.sha256");

pub struct NodeMermaidRenderer {
    executable: PathBuf,
    timeout: Duration,
    worker: Mutex<Option<Worker>>,
    cache: moka::sync::Cache<String, String>,
}

impl NodeMermaidRenderer {
    pub fn new(executable: PathBuf, timeout: Duration) -> Result<Self, RenderError> {
        if !executable.is_absolute() || timeout.is_zero() {
            return Err(RenderError::InvalidInput(
                "Node.js requires an absolute executable path and a positive timeout".into(),
            ));
        }
        Ok(Self {
            executable,
            timeout,
            worker: Mutex::new(None),
            cache: moka::sync::Cache::builder()
                .max_capacity(CACHE_BYTES)
                .weigher(|_: &String, svg: &String| u32::try_from(svg.len()).unwrap_or(u32::MAX))
                .build(),
        })
    }

    pub fn render_cancellable(
        &self,
        input: &RenderInput,
        cancelled: &AtomicBool,
    ) -> Result<RenderOutput, RenderError> {
        if input.kind != DiagramKind::Mermaid {
            return Err(RenderError::UnsupportedKind);
        }
        let deadline = Deadline::new(self.timeout, cancelled);
        if input.source.trim().is_empty() {
            deadline.remaining().map_err(RenderError::Runtime)?;
            return Self::output(
                input,
                String::new(),
                Self::profile(&self.executable, "unused"),
            )
            .map_err(RenderError::Runtime);
        }
        self.render_with_worker(input, &deadline)
            .map_err(RenderError::Runtime)
    }

    fn acquire(&self, deadline: &Deadline<'_>) -> Result<MutexGuard<'_, Option<Worker>>, String> {
        loop {
            let remaining = deadline.remaining()?;
            match self.worker.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(_)) => return Err("Node.js worker unavailable".into()),
                Err(TryLockError::WouldBlock) => {
                    std::thread::park_timeout(remaining.min(Duration::from_millis(2)))
                }
            }
        }
    }

    fn connected(&self, deadline: &Deadline<'_>) -> Result<MutexGuard<'_, Option<Worker>>, String> {
        let mut slot = self.acquire(deadline)?;
        if let Some(current) = slot.as_mut()
            && !current.is_current(&self.executable)?
        {
            *slot = None;
        }
        if slot.is_none() {
            *slot = Some(Worker::start(&self.executable, deadline)?);
        }
        Ok(slot)
    }
    fn render_with_worker(
        &self,
        input: &RenderInput,
        deadline: &Deadline<'_>,
    ) -> Result<RenderOutput, String> {
        let mut slot = self.connected(deadline)?;
        let worker = slot.as_mut().ok_or("Missing Node.js worker")?;
        let identity = Self::profile(&worker.identity.executable, &worker.identity.version);
        let key = Self::key(input, &identity);
        deadline.remaining()?;
        let mut publish = None;
        let svg = if let Some(svg) = self.cache.get(&key) {
            svg
        } else {
            let request = Self::request(input);
            let svg = match worker.render(&request, deadline) {
                Ok(svg) => svg,
                Err(err) => {
                    *slot = None;
                    return Err(err);
                }
            };
            publish = Some(svg.clone());
            svg
        };
        let out = Self::output(input, svg, identity)?;
        deadline.remaining()?;
        if let Some(svg) = publish {
            self.cache.insert(key, svg);
        }
        Ok(out)
    }

    fn request(input: &RenderInput) -> serde_json::Value {
        let preset = DiagramColorPreset::for_render_input(input);
        MermaidRenderRequest::new(&input.source, &preset).to_json_value()
    }

    fn key(input: &RenderInput, identity: &str) -> String {
        let runtime = runtime::MERMAID;
        let base = CacheFingerprintOps::render(
            input,
            runtime.version,
            runtime.checksum,
            env!("CARGO_PKG_VERSION"),
            CHECKSUMS,
        );
        CacheFingerprintOps::with_resource(base, Some(identity))
    }
    fn output(input: &RenderInput, svg: String, identity: String) -> Result<RenderOutput, String> {
        let result = DiagramResult::Ok(MermaidRenderOps::unique_svg_instance(svg));
        let out = RenderOutputFactory::from_diagram_result(
            input,
            result,
            runtime::MERMAID,
            env!("CARGO_PKG_VERSION"),
            CHECKSUMS,
        )
        .map_err(|e| e.to_string())?;
        let mut out = RenderOutputFactory::bind_resource(out, Some(&identity));
        out.profile.id = "katana-mermaid-node".into();
        out.profile.description = Some(identity);

        Ok(out)
    }
    fn profile(path: &Path, version: &str) -> String {
        format!(
            "Node.js {version} ({}) / ZenUML {}",
            path.display(),
            crate::markdown::runtime_assets::MERMAID_ZENUML_JS_CHECKSUM
        )
    }
}

impl Renderer for NodeMermaidRenderer {
    fn render(&self, input: &RenderInput) -> Result<RenderOutput, RenderError> {
        self.render_cancellable(input, &AtomicBool::new(false))
    }
}

#[cfg(test)]
#[path = "../../../tests/node_support/mod.rs"]
mod test_node;
