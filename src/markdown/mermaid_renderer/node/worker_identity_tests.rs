use super::*;
use crate::markdown::mermaid_renderer::node::test_node;

#[test]
fn cancelled_start_and_non_executable_path_report_distinct_causes() {
    let cancelled = AtomicBool::new(true);
    let deadline = Deadline::new(std::time::Duration::from_secs(10), &cancelled);
    let path = std::env::temp_dir();
    assert_eq!(
        Worker::start(&path, &deadline).err().as_deref(),
        Some("Node.js render cancelled")
    );
    cancelled.store(false, std::sync::atomic::Ordering::Release);
    assert!(
        Worker::start(&path, &deadline)
            .err()
            .is_some_and(|e| e.contains("Cannot start"))
    );
}

#[test]
fn cached_worker_requires_both_executable_paths() -> Result<(), Box<dyn std::error::Error>> {
    let executable = test_node::executable();
    let cancelled = AtomicBool::new(false);
    let deadline = Deadline::new(std::time::Duration::from_secs(20), &cancelled);
    let mut worker = Worker::start(&executable, &deadline)?;
    assert!(worker.is_current(&executable)?);
    let missing = executable.with_file_name("missing-katana-node");
    assert!(Worker::verify(&worker.identity, &missing).is_err());
    assert!(worker.is_current(&missing).is_err());
    worker.identity.executable = missing;
    assert!(worker.is_current(&executable).is_err());
    Ok(())
}

#[test]
fn cached_renderer_rejects_lost_runtime_and_cancelled_empty_input()
-> Result<(), Box<dyn std::error::Error>> {
    let mut renderer =
        NodeMermaidRenderer::new(test_node::executable(), std::time::Duration::from_secs(20))?;
    let cancelled = AtomicBool::new(true);
    let result = renderer.render_cancellable(&input(" "), &cancelled);
    assert!(result.unwrap_err().to_string().contains("cancelled"));
    assert!(renderer.render(&input(" "))?.svg.is_empty());
    let source = input("graph TD; A-->B");
    assert!(renderer.render(&source)?.width > 0.0);
    let cached = renderer.render(&source)?;
    assert!(cached.width > 0.0);
    renderer.executable = renderer.executable.with_file_name("missing-katana-node");
    assert!(
        renderer
            .render(&source)
            .unwrap_err()
            .to_string()
            .contains("unavailable")
    );
    Ok(())
}

#[test]
fn invalid_bundled_script_is_rejected_before_launch() {
    let error = MermaidRuntimeScripts::packaged(&[0xff]).unwrap_err();
    assert!(error.contains("UTF-8"));
}
