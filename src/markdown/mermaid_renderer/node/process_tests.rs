use super::HostProcess;
impl HostProcess {
    pub(in crate::markdown::mermaid_renderer::node) fn terminate_for_test(
        &mut self,
    ) -> std::io::Result<()> {
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }
}

use super::{Deadline, receive_result};
use std::sync::{atomic::AtomicBool, mpsc};
use std::time::Duration;

#[test]
fn missing_pipes_and_disconnected_exchange_reap_the_worker() -> Result<(), String> {
    let path = super::super::test_node::executable();
    let spawn = || {
        crate::system::ProcessService::create_command(&path)
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())
    };
    let result = HostProcess::connect(spawn()?);
    assert_eq!(result.err().as_deref(), Some("Missing Node.js pipes"));
    let mut child = spawn()?;
    let (send, receive) = mpsc::channel::<Result<(), String>>();
    drop(send);
    let cancelled = AtomicBool::new(false);
    let result = receive_result(
        receive,
        &Deadline::new(Duration::from_secs(10), &cancelled),
        &mut child,
    );
    child.wait().map_err(|e| e.to_string())?;
    assert_eq!(result.unwrap_err(), "Node.js pipe disconnected");
    Ok(())
}

#[test]
fn startup_reports_the_selected_path_and_io_errors() {
    let absent =
        super::super::test_node::executable().with_file_name("missing-katana-render-runtime-node");
    let err = HostProcess::start(&absent)
        .err()
        .expect("missing executable");
    assert!(
        err.contains("Cannot start Node.js") && err.contains("missing-katana-render-runtime-node")
    );
    let issue = std::io::Error::other("startup unavailable");
    assert_eq!(super::io_error(issue), "startup unavailable");
}

#[test]
fn cancelled_exchange_does_not_write_a_message() -> Result<(), String> {
    let mut process = HostProcess::start(&super::super::test_node::executable())?;
    let cancelled = AtomicBool::new(true);
    let deadline = Deadline::new(Duration::from_secs(10), &cancelled);
    let result = process.exchange(&deadline, |_| Ok(()));
    assert_eq!(result.unwrap_err(), "Node.js render cancelled");
    assert!(process.alive()?);
    Ok(())
}

#[test]
fn receive_requires_both_a_result_and_an_active_request() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::new(Duration::from_secs(10), &cancel);
    let mut process = HostProcess::start(&super::super::test_node::executable())?;
    let (send, receive) = mpsc::channel::<Result<(), String>>();
    send.send(Ok(())).map_err(|e| e.to_string())?;
    receive_result(receive, &deadline, &mut process.child)?;
    cancel.store(true, std::sync::atomic::Ordering::Release);
    let (_send, receive) = mpsc::channel::<Result<(), String>>();
    let err = receive_result(receive, &deadline, &mut process.child).unwrap_err();
    assert_eq!(err, "Node.js render cancelled");
    assert!(!process.alive()?);
    Ok(())
}

#[test]
fn silent_worker_is_reaped_when_input_stays_open_past_deadline() -> Result<(), String> {
    let mut process = HostProcess::start(&super::super::test_node::executable())?;
    let cancel = AtomicBool::new(false);
    let deadline = Deadline::new(Duration::from_millis(25), &cancel);
    let (_sender, receive) = mpsc::channel::<Result<(), String>>();
    let err = receive_result(receive, &deadline, &mut process.child).unwrap_err();
    assert_eq!(err, "Node.js render timed out");
    assert!(!process.alive()?);
    Ok(())
}
