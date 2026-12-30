use super::super::NodeMermaidRenderer;
use super::*;
use crate::{RenderInput, Renderer, renderer::DiagramKind};
use std::sync::atomic::AtomicBool;

fn input(source: &str) -> RenderInput {
    RenderInput {
        source: source.into(),
        kind: DiagramKind::Mermaid,
        config: Default::default(),
        context: Default::default(),
        policy: Default::default(),
    }
}

#[test]
fn completed_worker_can_be_replaced_after_termination() -> Result<(), Box<dyn std::error::Error>> {
    let renderer = NodeMermaidRenderer::new(
        super::super::test_node::executable(),
        std::time::Duration::from_secs(20),
    )?;
    let source = input("graph TD; A-->B");
    let first = renderer.render(&source)?;
    {
        let mut slot = renderer.worker.lock().expect("worker mutex");
        let worker = slot.as_mut().expect("worker started");
        worker.process.terminate_for_test()?;
        assert!(!worker.process.alive()?);
    }
    let next = renderer.render(&input("graph TD; B-->C"))?;
    assert_ne!(first.cache_fingerprint, next.cache_fingerprint);
    assert!(next.width > 0.0 && next.height > 0.0);
    Ok(())
}

#[test]
fn interrupted_exchange_never_returns_a_partial_svg() -> Result<(), Box<dyn std::error::Error>> {
    let cancelled = AtomicBool::new(false);
    let deadline = Deadline::new(std::time::Duration::from_secs(20), &cancelled);
    let mut worker = Worker::start(&super::super::test_node::executable(), &deadline)?;
    let request = NodeMermaidRenderer::request(&input("graph TD; A-->B"));
    let response = worker.process.exchange(&deadline, |pipe| {
        cancelled.store(true, std::sync::atomic::Ordering::Release);
        pipe.render(&request)
    });
    assert!(response.unwrap_err().contains("cancelled"));
    Ok(())
}

#[test]
fn active_worker_obeys_render_deadline() -> Result<(), Box<dyn std::error::Error>> {
    use std::time::Duration;
    let active = AtomicBool::new(false);
    let mut worker = Worker::start(
        &super::super::test_node::executable(),
        &Deadline::new(Duration::from_secs(20), &active),
    )?;
    let request = NodeMermaidRenderer::request(&input("graph TD; A-->B"));
    let result = worker.render(&request, &Deadline::new(Duration::from_millis(1), &active));
    assert!(result.unwrap_err().contains("timed out"));
    Ok(())
}
