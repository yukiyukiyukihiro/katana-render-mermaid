use super::super::js_runtime_scripts::MermaidRuntimeScripts;
use super::bridge;
use serde::Serialize;
use serde_json::Value;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::PathBuf;
use std::process::{ChildStdin, ChildStdout};

const FRAME_LIMIT: u64 = 64 * 1024 * 1024;

pub(super) struct Channel<W: Write = ChildStdin, R: Read = ChildStdout> {
    input: BufWriter<W>,
    output: BufReader<R>,
    zenuml_sent: bool,
}

#[derive(Serialize)]
struct RenderMessage<'a> {
    request: &'a Value,
    plugins: Option<Vec<(&'static str, &'static str)>>,
}

#[derive(serde::Deserialize)]
pub(super) struct Identity {
    pub version: String,
    pub executable: PathBuf,
}

#[derive(Serialize)]
struct Bootstrap<'a> {
    names: &'static [&'static str],
    scripts: Vec<(&'static str, &'a str)>,
}

impl<W: Write, R: Read> Channel<W, R> {
    pub(super) fn new(input: W, output: R) -> Self {
        Self {
            input: BufWriter::new(input),
            output: BufReader::new(output),
            zenuml_sent: false,
        }
    }

    pub(super) fn initialize(
        &mut self,
        scripts: Vec<(&'static str, &str)>,
    ) -> Result<Identity, String> {
        let id: Identity = serde_json::from_value(self.read()?)
            .map_err(|e| format!("Invalid Node.js identity: {e}"))?;
        self.write(&Bootstrap {
            names: bridge::NAMES,
            scripts,
        })?;
        let ready = self.read()?;
        if ready["ready"] != true {
            return Err("Node.js could not load the Mermaid runtime".into());
        }
        Ok(id)
    }

    pub(super) fn render(&mut self, request: &Value) -> Result<String, String> {
        /* WHY: 大きなZenUMLプラグインは同じワーカーへの初回のZenUML要求だけで転送する。 */
        let send_plugins = !self.zenuml_sent && request["diagramType"] == "zenuml";
        self.write(&RenderMessage {
            request,
            plugins: send_plugins.then(MermaidRuntimeScripts::zenuml),
        })?;
        self.zenuml_sent |= send_plugins;
        loop {
            let mut frame = self.read()?;
            if let Some(Value::String(svg)) = frame.get_mut("svg").map(Value::take) {
                return super::super::js_runtime::rendered_svg(svg);
            }
            let name = frame["call"].as_str().ok_or("Invalid Node.js callback")?;
            let args = frame["args"]
                .as_array()
                .ok_or("Invalid Node.js arguments")?;
            self.write(&bridge::answer(name, args))?;
        }
    }

    fn write(&mut self, payload: &impl Serialize) -> Result<(), String> {
        serde_json::to_writer(&mut self.input, payload)
            .map_err(|e| format!("Node.js input failed: {e}"))?;
        self.input
            .write_all(b"\n")
            .and_then(|()| self.input.flush())
            .map_err(|e| format!("Node.js input failed: {e}"))
    }

    fn read(&mut self) -> Result<Value, String> {
        let mut line = Vec::new();
        let size = self
            .output
            .by_ref()
            .take(FRAME_LIMIT + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| format!("Node.js output failed: {e}"))?;
        if size == 0 {
            return Err("Node.js exited before delivering a complete result".into());
        }
        if size as u64 > FRAME_LIMIT || line.last() != Some(&b'\n') {
            return Err("Invalid Node.js frame length".into());
        }
        let value: Value =
            serde_json::from_slice(&line).map_err(|e| format!("Invalid Node.js output: {e}"))?;
        if let Some(error) = value["error"].as_str() {
            return Err(format!("Node.js: {error}"));
        }
        Ok(value)
    }
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
