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
        let mut input = Vec::new();
        let mut data = raw.as_bytes();
        let mut pipe = test_channel(&mut input, &mut data);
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
    let (mut input, mut output) = (BrokenPipe, BrokenPipe);
    let mut pipe = test_channel(&mut input, &mut output);
    assert!(pipe.read().unwrap_err().contains("output failed"));
    assert!(pipe.write(&json!({})).unwrap_err().contains("input failed"));
    assert!(
        pipe.write(&json!("a".repeat(32768)))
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

#[test]
fn initialization_distinguishes_a_closed_input_from_a_missing_ack() {
    let id = b"{\"version\":\"v26\",\"executable\":\"/node\"}\n";
    let mut no_input = Channel::new(BrokenPipe, &id[..]);
    let mut no_ack = Channel::new(Vec::new(), &id[..]);
    assert!(
        no_input
            .initialize(vec![])
            .err()
            .is_some_and(|e| e.contains("input failed"))
    );
    assert!(
        no_ack
            .initialize(vec![])
            .err()
            .is_some_and(|e| e.contains("exited"))
    );
}

#[derive(Default)]
struct SingleFrame {
    flushed: bool,
}

impl Write for SingleFrame {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.flushed {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed = true;
        Ok(())
    }
}

#[test]
fn render_rejects_a_closed_pipe_before_request_or_during_callback() {
    let reply = b"{\"call\":\"__katanaIsValidCssColor\",\"args\":[\"red\"]}\n";
    let mut first = Channel::new(BrokenPipe, &reply[..]);
    let mut second = Channel::new(SingleFrame::default(), &reply[..]);
    for result in [first.render(&json!({})), second.render(&json!({}))] {
        assert!(result.unwrap_err().contains("input failed"));
    }
}

#[test]
fn bootstrap_ack_and_callback_frames_round_trip() -> Result<(), String> {
    let frames = concat!(
        "{\"version\":\"v26\",\"executable\":\"/node\"}\n",
        "{\"ready\":true}\n",
        "{\"call\":\"__katanaIsValidCssColor\",\"args\":[\"red\"]}\n",
        "{\"svg\":\"<svg></svg>\"}\n"
    );
    let mut bytes = Vec::new();
    {
        let mut data = frames.as_bytes();
        let mut pipe = test_channel(&mut bytes, &mut data);
        let identity = pipe.initialize(vec![("test.js", "const mode = 1;")])?;
        assert_eq!(identity.version, "v26");
        assert_eq!(pipe.render(&json!({"source":"diagram"}))?, "<svg></svg>");
    }
    let rows = bytes
        .split(|&byte| byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(serde_json::from_slice::<serde_json::Value>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["scripts"][0][0], "test.js");
    assert_eq!(rows[1]["request"]["source"], "diagram");
    assert_eq!(rows[2]["value"], true);
    Ok(())
}

fn test_channel<'a>(
    input: &'a mut dyn Write,
    output: &'a mut dyn Read,
) -> Channel<&'a mut dyn Write, &'a mut dyn Read> {
    Channel::new(input, output)
}
