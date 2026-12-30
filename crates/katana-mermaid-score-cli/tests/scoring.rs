use std::process::Command;

#[test]
fn score_binary_renders_with_the_packaged_runtime() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().canonicalize()?;
    let input = dir.join("diagram.mmd");
    let output = dir.join("diagram.svg");
    let receipt = dir.join("receipt.json");
    std::fs::write(&input, "graph TD; start-->done")?;
    let render = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mermaid-score"));
        cmd.env_remove("MERMAID_JS")
            .env("TMPDIR", &dir)
            .env("TMP", &dir)
            .env("TEMP", &dir)
            .args(["mermaid", "render", "--input"])
            .arg(&input);
        cmd
    };
    let plain = render().output()?;
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    assert!(std::str::from_utf8(&plain.stdout)?.contains("<svg"));
    std::fs::write(&input, "graph TD; start-->review-->done")?;
    let recorded = render()
        .arg("--output")
        .arg(&output)
        .arg("--render-attestation")
        .arg(&receipt)
        .args(["--attempt-token", "score-smoke"])
        .output()?;
    assert!(
        recorded.status.success(),
        "{}",
        String::from_utf8_lossy(&recorded.stderr)
    );
    assert!(std::fs::read_to_string(output)?.contains("</svg>"));
    let report: serde_json::Value = serde_json::from_slice(&std::fs::read(receipt)?)?;
    assert_eq!(report["cliVersion"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        report["bindingsBefore"]["runtime"],
        report["bindingsAfter"]["runtime"]
    );
    assert!(report["bindingsBefore"]["runtime"]["path"].is_string());
    let runtime = report["runtime"]["path"]
        .as_str()
        .ok_or("missing runtime path")?;
    let explicit_receipt = dir.join("explicit.json");
    /* WHY: 記録付きの2回目も実際にJSを呼ぶよう、編集後の入力を与える。 */
    std::fs::write(&input, "graph TD; start-->edited-->done")?;
    let explicit = render()
        .arg("--runtime")
        .arg(runtime)
        .arg("--output")
        .arg(dir.join("explicit.svg"))
        .arg("--render-attestation")
        .arg(&explicit_receipt)
        .args(["--attempt-token", "score-explicit"])
        .output()?;
    assert!(
        explicit.status.success(),
        "{}",
        String::from_utf8_lossy(&explicit.stderr)
    );
    let pinned: serde_json::Value = serde_json::from_slice(&std::fs::read(explicit_receipt)?)?;
    assert_eq!(pinned["runtime"], report["runtime"]);
    let plain_file = dir.join("plain.svg");
    let saved = render().arg("--output").arg(&plain_file).output()?;
    assert!(saved.status.success());
    assert!(std::fs::read_to_string(plain_file)?.contains("</svg>"));
    let rejected = render().arg("--output").arg(&dir).output()?;
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("failed to write"));
    Ok(())
}
