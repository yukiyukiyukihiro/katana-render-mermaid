use std::path::PathBuf;

pub(super) fn executable() -> PathBuf {
    if let Some(path) = std::env::var_os("KATANA_TEST_NODE") {
        return path.into();
    }
    let result = katana_render_support::process::ProcessService::create_command("node")
        .args(["-p", "process.execPath"])
        .output()
        .expect("Node.js is required for the node feature tests");
    assert!(result.status.success());
    String::from_utf8(result.stdout)
        .expect("Node.js executable path")
        .trim()
        .into()
}
