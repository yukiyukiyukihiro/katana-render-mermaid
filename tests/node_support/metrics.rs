use super::{
    DiagramKind, NodeMermaidRenderer, RenderInput, Renderer, Result, RuntimePathResolver, hex,
    node_support, run,
};
use std::time::Duration;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const BACKEND: &str = "KATANA_MERMAID_SAMPLE_BACKEND";
const TARGET: &str = "metrics::isolated_render_and_redisplay";
const JA: &str = include_str!("../fixtures/mermaid/ja/01-flowchart.md");

#[test]
fn isolated_render_and_redisplay() -> Result<()> {
    match std::env::var(BACKEND) {
        Ok(backend) => measure(&backend),
        Err(std::env::VarError::NotPresent) => {
            for backend in ["embedded-v8", "node"] {
                launch(backend)?;
            }
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

fn launch(backend: &str) -> Result<()> {
    /* WHY: 先に使った実行系の常駐メモリとV8のSVGキャッシュを次の測定へ持ち込まない。 */
    let cache = tempfile::tempdir()?;
    let out = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", TARGET, "--nocapture"])
        .env(BACKEND, backend)
        .env_remove("MERMAID_JS")
        .env("TMPDIR", cache.path())
        .env("TMP", cache.path())
        .env("TEMP", cache.path())
        .output()?;
    let stdout = String::from_utf8(out.stdout)?;
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows = stdout
        .lines()
        .filter(|s| s.starts_with("mermaid-rss "))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 3, "{stdout}");
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

fn measure(backend: &str) -> Result<()> {
    let mut system = System::new()?;
    let node = backend == "node";
    let (_, body) = JA.split_once("~~~mermaid\n").ok_or("missing flowchart")?;
    let (source, _) = body.split_once("\n~~~").ok_or("unterminated flowchart")?;
    let mut input = RenderInput {
        kind: DiagramKind::Mermaid,
        source: source.into(),
        config: Default::default(),
        context: Default::default(),
        policy: Default::default(),
    };
    let renderer: Box<dyn Renderer> = match backend {
        "node" => Box::new(NodeMermaidRenderer::new(
            node_support::executable(),
            Duration::from_secs(30),
        )?),
        "embedded-v8" => RuntimePathResolver::resolve_renderer(DiagramKind::Mermaid, None, None)?.1,
        _ => return Err("unknown backend".into()),
    };
    let mut first = None;
    for phase in ["cold", "redisplay", "edited"] {
        if phase == "edited" {
            input.source.push_str("\n    F --> G[完了]");
        }
        let (out, micros) = run(renderer.as_ref(), &input)?;
        let (parent, child) = rss(&mut system)?;
        assert!(parent > 0);
        assert_eq!(child > 0, node);
        assert!(out.width > 0.0 && out.height > 0.0 && out.diagnostics.errors.is_empty());
        if let Some(key) = &first {
            assert_eq!(key == &out.cache_fingerprint, phase == "redisplay");
        } else {
            first = Some(out.cache_fingerprint.clone());
        }
        let row = serde_json::json!({
            "backend":backend,"phase":phase,"render_us":micros,
            "parent_rss_bytes":parent,"child_rss_bytes":child,"total_rss_bytes":parent+child,
            "sample":"after_render","input_sha256":hex(input.source.as_bytes())?,
            "platform":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "runtime":out.runtime,"profile":out.profile,"package":env!("CARGO_PKG_VERSION"),
            "lock_sha256":hex(include_bytes!("../../Cargo.lock"))?,
        });
        println!("mermaid-rss {row}");
    }
    Ok(())
}

fn rss(system: &mut System) -> Result<(u64, u64)> {
    let me = Pid::from_u32(std::process::id());
    let kind = ProcessRefreshKind::nothing().without_tasks();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let mut ids = vec![me];
    ids.extend(
        system
            .processes()
            .iter()
            .filter(|(_, p)| p.parent() == Some(me))
            .map(|(id, _)| *id),
    );
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&ids), true, kind.with_memory());
    let usage = |id| {
        system
            .process(id)
            .map(|p| p.memory())
            .ok_or("process disappeared")
    };
    let mut child = 0;
    for &pid in &ids[1..] {
        child += usage(pid)?;
    }
    Ok((usage(me)?, child))
}
