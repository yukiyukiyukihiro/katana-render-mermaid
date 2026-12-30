use super::Channel;
use serde_json::json;
use std::io::{self, Read, Write};

#[test]
fn malformed_worker_output_is_rejected_before_rendering() {
    for (raw, reason) in [
        ("{}\n", "identity"),
        (
            "{\"version\":\"v26\",\"executable\":\"/node\"}\n{}\n",
            "could not load",
        ),
        ("", "exited"),
        ("{", "frame length"),
        ("{\n", "Invalid Node.js output"),
        (
            "{\"error\":\"initialization failed\"}\n",
            "initialization failed",
        ),
    ] {
        let mut pipe = Channel::new(Vec::new(), raw.as_bytes());
        assert!(
            pipe.initialize(vec![])
                .err()
                .is_some_and(|e| e.contains(reason)),
            "{raw}"
        );
    }
}

struct BrokenPipe;
impl Read for BrokenPipe {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}
impl Write for BrokenPipe {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

#[test]
fn broken_transport_is_an_error_in_both_directions() {
    let mut pipe = Channel::new(BrokenPipe, BrokenPipe);
    assert!(pipe.read().unwrap_err().contains("output failed"));
    assert!(pipe.write(&json!({})).unwrap_err().contains("input failed"));
    assert!(
        pipe.write(&"a".repeat(32768))
            .unwrap_err()
            .contains("input failed")
    );
}

#[test]
fn incomplete_callbacks_do_not_produce_a_result() {
    for (response, reason) in [("{}\n", "callback"), ("{\"call\":\"name\"}\n", "arguments")] {
        let mut pipe = Channel::new(Vec::new(), response.as_bytes());
        assert!(pipe.render(&json!({})).unwrap_err().contains(reason));
    }
}
