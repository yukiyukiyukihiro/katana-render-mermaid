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

#[test]
fn malformed_output_and_unsupported_input_fail() -> Result<(), Box<dyn std::error::Error>> {
    let mut source = input("graph TD; A-->B");
    let bad = NodeMermaidRenderer::output(&source, "<bogus".into(), "Node.js".into());
    assert!(bad.is_err());
    let renderer = NodeMermaidRenderer::new(
        super::super::test_node::executable(),
        std::time::Duration::from_secs(5),
    )?;
    source.kind = DiagramKind::MathJax;
    assert!(matches!(
        renderer.render(&source),
        Err(crate::RenderError::UnsupportedKind)
    ));
    Ok(())
}

#[test]
fn busy_or_poisoned_workers_do_not_hang() -> Result<(), Box<dyn std::error::Error>> {
    let r = NodeMermaidRenderer::new(
        super::super::test_node::executable(),
        std::time::Duration::from_secs(5),
    )?;
    let cancelled = AtomicBool::new(false);
    let lock = r.worker.lock().expect("available worker");
    let timeout = Deadline::new(std::time::Duration::from_millis(20), &cancelled);
    assert!(
        r.acquire(&timeout)
            .err()
            .is_some_and(|s| s.contains("timed out"))
    );
    drop(lock);
    let poisoned = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                let _guard = r.worker.lock().expect("initial healthy worker");
                std::panic::resume_unwind(Box::new("worker stopped"));
            })
            .join()
    });
    assert!(poisoned.is_err());
    assert!(
        r.render(&input("graph TD; A-->B"))
            .unwrap_err()
            .to_string()
            .contains("worker unavailable")
    );
    Ok(())
}

#[test]
fn inconsistent_node_identity_is_rejected() {
    let executable = super::super::test_node::executable();
    let mut id = Identity {
        executable: executable.clone(),
        version: String::new(),
    };
    assert!(
        Worker::verify(&id, &executable)
            .unwrap_err()
            .contains("version")
    );
    id.version = "v26".into();
    assert!(Worker::verify(&id, &std::env::temp_dir()).is_err());
    id.executable = executable.with_file_name("missing-katana-node");
    assert!(Worker::verify(&id, &executable).is_err());
}

#[path = "worker_identity_tests.rs"]
mod identity;
