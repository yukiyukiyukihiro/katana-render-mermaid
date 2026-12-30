use super::{Result, hex};
use serde_json::{Value, json};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

pub(super) fn measurements(backend: &str, stdout: &str) -> Result<()> {
    let rows = stdout
        .lines()
        .filter_map(|s| s.split_once("mermaid-rss ").map(|(_, payload)| payload))
        .map(serde_json::from_str::<Value>)
        .collect::<serde_json::Result<Vec<_>>>()?;
    assert_eq!(rows.len(), 3, "{stdout}");
    for (row, phase) in rows.iter().zip(["cold", "redisplay", "edited"]) {
        assert_eq!(row["phase"], phase);
        assert_eq!(row["backend"], backend);
        let parent = row["parent_rss_bytes"].as_u64().ok_or("missing RSS")?;
        let child = row["child_rss_bytes"].as_u64().ok_or("missing child RSS")?;
        assert_eq!(row["total_rss_bytes"], parent + child);
        assert!(row["render_us"].is_u64());
        println!("mermaid-rss {row}");
    }
    assert_eq!(rows[0]["input_sha256"], rows[1]["input_sha256"]);
    assert_ne!(rows[0]["input_sha256"], rows[2]["input_sha256"]);
    write(backend, &rows)
}

pub(super) fn write(name: &str, rows: &[Value]) -> Result<()> {
    let Some(dir) = std::env::var_os("KATANA_MERMAID_REPORT_DIR") else {
        return Ok(());
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir)?;
    let data = json!({
        "schema":1,"revision":std::env::var("GITHUB_SHA").ok(),
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "package":env!("CARGO_PKG_VERSION"),
        "lock_sha256":hex(include_bytes!("../../Cargo.lock"))?,
        "rows":rows,
    });
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join(format!("{name}.json")))?;
    serde_json::to_writer(&mut file, &data)?;
    file.flush()?;
    Ok(())
}
