use super::protocol::Channel;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

pub(super) struct Deadline<'a> {
    start: Instant,
    timeout: Duration,
    cancelled: &'a AtomicBool,
}
impl<'a> Deadline<'a> {
    pub(super) fn new(timeout: Duration, cancelled: &'a AtomicBool) -> Self {
        Self {
            start: Instant::now(),
            timeout,
            cancelled,
        }
    }
    pub(super) fn remaining(&self) -> Result<Duration, String> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err("Node.js render cancelled".into());
        }
        self.timeout
            .checked_sub(self.start.elapsed())
            .filter(|t| !t.is_zero())
            .ok_or_else(|| "Node.js render timed out".to_string())
    }
}

pub(super) struct HostProcess {
    child: Child,
    channel: Channel,
}

impl HostProcess {
    pub(super) fn start(path: &Path) -> Result<Self, String> {
        let mut command = crate::system::ProcessService::create_command(path);
        command
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .args([
                "--input-type=commonjs",
                "--eval",
                include_str!("worker.cjs"),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let child = command
            .spawn()
            .map_err(|e| format!("Cannot start Node.js ({}): {e}", path.display()))?;
        Self::connect(child)
    }

    fn connect(mut child: Child) -> Result<Self, String> {
        match (child.stdin.take(), child.stdout.take()) {
            (Some(input), Some(output)) => Ok(Self {
                child,
                channel: Channel::new(input, output),
            }),
            _ => {
                stop(&mut child);
                Err("Missing Node.js pipes".into())
            }
        }
    }
    pub(super) fn alive(&mut self) -> Result<bool, String> {
        self.child
            .try_wait()
            .map(|exit| exit.is_none())
            .map_err(io_error)
    }

    pub(super) fn exchange<T: Send>(
        &mut self,
        deadline: &Deadline<'_>,
        call: impl FnOnce(&mut Channel) -> Result<T, String> + Send,
    ) -> Result<T, String> {
        deadline.remaining()?;
        let channel = &mut self.channel;
        let child = &mut self.child;
        /* WHY: 子プロセスが入出力を止めても、呼び出し元から終了できるよう監視する。 */
        std::thread::scope(|scope| {
            let (send, receive) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .spawn_scoped(scope, move || {
                    let _ = send.send(call(channel));
                })
                .map_err(io_error)?;
            receive_result(receive, deadline, child)
        })
    }
}

fn receive_result<T>(
    receive: mpsc::Receiver<Result<T, String>>,
    deadline: &Deadline<'_>,
    child: &mut Child,
) -> Result<T, String> {
    const POLL: Duration = Duration::from_millis(10);
    loop {
        let remaining = match deadline.remaining() {
            Ok(time) => time,
            Err(error) => {
                stop(child);
                return Err(error);
            }
        };
        match receive.recv_timeout(remaining.min(POLL)) {
            Ok(result) => {
                deadline.remaining()?;
                return result;
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                return Err("Node.js pipe disconnected".into());
            }
        }
    }
}
pub(super) fn io_error(error: std::io::Error) -> String {
    error.to_string()
}

fn stop(child: &mut Child) {
    /* WHY: 終了済みとの競合でもwaitを省略せず、終了要求と回収の両方の結果を残す。 */
    let killed = child.kill();
    let reaped = child.wait();
    tracing::debug!(pid = child.id(), ?killed, ?reaped, "Stopped Node.js worker");
}

impl Drop for HostProcess {
    fn drop(&mut self) {
        stop(&mut self.child);
    }
}

#[cfg(test)]
#[path = "process_tests.rs"]
mod tests;
