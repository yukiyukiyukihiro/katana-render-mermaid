use katana_render_mermaid::{
    NodeMermaidRenderer, RenderError, RenderInput, Renderer, renderer::DiagramKind,
};
use std::{sync::atomic::AtomicBool, time::Duration};

mod node_support;
use node_support::executable;
fn input(source: &str) -> RenderInput {
    RenderInput {
        kind: DiagramKind::Mermaid,
        source: source.to_owned(),
        config: Default::default(),
        context: Default::default(),
        policy: Default::default(),
    }
}

#[test]
fn official_svg_cache_and_errors() -> Result<(), RenderError> {
    let node = NodeMermaidRenderer::new(executable(), Duration::from_secs(20))?;
    let source = input("graph TD; A[東京] --> B[Node]");
    let first = node.render(&source)?;
    assert!(first.svg.contains("<svg") && first.width > 0.0 && first.height > 0.0);
    assert!(first.diagnostics.errors.is_empty());
    let expected = std::fs::canonicalize(executable()).expect("selected node");
    assert!(first.profile.description.as_deref().is_some_and(|s| {
        s.contains("Node.js v")
            && s.contains(
                &expected
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_owned(),
            )
    }));
    let second = node.render(&source)?;
    assert_eq!(first.cache_fingerprint, second.cache_fingerprint);
    assert_ne!(first.svg, second.svg);
    let changed = node.render(&input("graph TD; A-->B-->C"))?;
    assert_ne!(changed.cache_fingerprint, first.cache_fingerprint);
    let cancelled = AtomicBool::new(true);
    assert!(
        node.render_cancellable(&source, &cancelled)
            .unwrap_err()
            .to_string()
            .contains("cancelled")
    );
    assert!(node.render(&input("not a Mermaid diagram")).is_err());
    assert!(node.render(&input("graph TD; B-->D"))?.svg.contains("<svg"));
    Ok(())
}

#[test]
fn missing_or_late_runtime_is_not_substituted() -> Result<(), RenderError> {
    assert!(NodeMermaidRenderer::new("node".into(), Duration::from_secs(1)).is_err());
    let missing = executable().with_file_name("absent-katana-node-executable");
    let node = NodeMermaidRenderer::new(missing, Duration::from_secs(1))?;
    assert!(node.render(&input("  \n"))?.svg.is_empty());
    let source = input("graph TD; A-->B");
    assert!(
        node.render(&source)
            .unwrap_err()
            .to_string()
            .contains("unavailable")
    );
    let late = NodeMermaidRenderer::new(executable(), Duration::from_nanos(1))?;
    assert!(
        late.render(&source)
            .unwrap_err()
            .to_string()
            .contains("timed out")
    );
    Ok(())
}

#[cfg(feature = "embedded-v8")]
#[test]
fn embedded_and_host_share_layout() -> Result<(), RenderError> {
    use katana_render_mermaid::RuntimePathResolver;
    let node = NodeMermaidRenderer::new(executable(), Duration::from_secs(20))?;
    let (_, v8) = RuntimePathResolver::resolve_renderer(DiagramKind::Mermaid, None, None)?;
    for text in [
        "graph TD; A[Tokyo] --> B[東京]",
        "sequenceDiagram\nA->>B: Hello",
        "classDiagram\nA <|-- B",
    ] {
        let diagram = input(text);
        let native = v8.render(&diagram)?;
        let external = node.render(&diagram)?;
        assert_eq!(
            (&native.view_box, native.width, native.height),
            (&external.view_box, external.width, external.height)
        );
        assert_eq!(native.diagnostics.errors, external.diagnostics.errors);
        assert_ne!(native.cache_fingerprint, external.cache_fingerprint);
    }
    Ok(())
}

#[cfg(feature = "embedded-v8")]
#[test]
fn full_c4_runs_under_the_normal_node_deadline() -> Result<(), Box<dyn std::error::Error>> {
    use katana_render_mermaid::RuntimePathResolver;
    let text = include_str!("fixtures/mermaid/en/08-02-c4-context-full.md");
    let (_, body) = text.split_once("~~~mermaid\n").ok_or("missing C4 input")?;
    let (source, _) = body.split_once("\n~~~").ok_or("unfinished C4 input")?;
    let diagram = input(source);
    let (_, v8) = RuntimePathResolver::resolve_renderer(DiagramKind::Mermaid, None, None)?;
    let node = NodeMermaidRenderer::new(executable(), Duration::from_secs(30))?;
    let native = v8.render(&diagram)?;
    let start = std::time::Instant::now();
    let external = node.render(&diagram)?;
    println!("C4 Node.js {:?}", start.elapsed());
    assert_eq!(
        (native.width, native.height, native.view_box),
        (external.width, external.height, external.view_box)
    );
    Ok(())
}

#[test]
fn lazy_zenuml_is_available_across_contexts() -> Result<(), RenderError> {
    let node = NodeMermaidRenderer::new(executable(), Duration::from_secs(30))?;
    for source in [
        "graph TD; A-->B",
        "zenuml\ntitle Order Service {}\n@Actor Client\nClient.method()",
        "graph TD; C-->D",
        "zenuml\nA->B: Hello",
    ] {
        let out = node.render(&input(source))?;
        assert!(out.svg.contains("<svg") && out.width > 0.0 && out.height > 0.0);
        assert!(out.diagnostics.errors.is_empty());
    }
    Ok(())
}
