use super::super::js_runtime_scripts::MermaidRuntimeScripts;
use super::process::{Deadline, HostProcess};
use super::protocol::Identity;
use crate::markdown::runtime_assets::RuntimeAsset;
use serde_json::Value;
use std::path::Path;
use std::time::SystemTime;

pub(super) struct Worker {
    process: HostProcess,
    pub identity: Identity,
    modified: SystemTime,
}

impl Worker {
    pub(super) fn start(path: &Path, deadline: &Deadline<'_>) -> Result<Self, String> {
        deadline.remaining()?;
        let modified = Self::modified(path)?;
        let mut process = HostProcess::start(path)?;
        let source =
            std::str::from_utf8(RuntimeAsset::mermaid().bytes()?).map_err(|e| e.to_string())?;
        let identity = process.exchange(deadline, |pipe| {
            pipe.initialize(MermaidRuntimeScripts::packaged(source))
        })?;
        Self::verify(&identity, path)?;
        Ok(Self {
            process,
            identity,
            modified,
        })
    }

    fn verify(identity: &Identity, path: &Path) -> Result<(), String> {
        let actual = identity
            .executable
            .canonicalize()
            .map_err(super::process::io_error)?;
        if actual != path.canonicalize().map_err(super::process::io_error)?
            || identity.version.is_empty()
        {
            return Err("Unexpected Node.js executable or missing version".into());
        }
        Ok(())
    }

    pub(super) fn is_current(&mut self, path: &Path) -> Result<bool, String> {
        Ok(self.process.alive()?
            && self.modified == Self::modified(path)?
            && path.canonicalize().map_err(super::process::io_error)?
                == self
                    .identity
                    .executable
                    .canonicalize()
                    .map_err(super::process::io_error)?)
    }

    fn modified(path: &Path) -> Result<SystemTime, String> {
        path.metadata()
            .and_then(|m| m.modified())
            .map_err(|e| format!("Node.js unavailable ({}): {e}", path.display()))
    }

    pub(super) fn render(
        &mut self,
        request: &Value,
        deadline: &Deadline<'_>,
    ) -> Result<String, String> {
        self.process.exchange(deadline, |pipe| pipe.render(request))
    }
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;
