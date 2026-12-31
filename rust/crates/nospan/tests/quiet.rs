//! Export problems are silent unless OTEL_LOG_LEVEL=debug. Runs this test
//! binary again as a child, so the child's stderr can be checked.

use std::{fs, process::Command};

const CHILD: &str = "NOSPAN_TEST_QUIET_CHILD";

/// In the child: export one span into a spool that cannot be written.
#[test]
fn child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let tel = nospan::init(nospan::Config::new("demo", "1"));
    assert!(tel.is_enabled());
    let _ = tel.finish(0);
}

fn stderr_of_child(debug: bool) -> String {
    let blocker = std::env::temp_dir().join(format!("nospan-quiet-{}-{debug}", std::process::id()));
    fs::write(&blocker, b"a file, not a directory").unwrap();
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "child", "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .env("NOSPAN_SPOOL", blocker.join("spool"))
        .env_remove("OTEL_EXPORTER_OTLP_ENDPOINT")
        .env_remove("OTEL_LOG_LEVEL");
    if debug {
        cmd.env("OTEL_LOG_LEVEL", "debug");
    }
    let output = cmd.output().unwrap();
    fs::remove_file(blocker).unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn export_problems_are_quiet_by_default() {
    assert!(!stderr_of_child(false).contains("nospan:"));
}

#[test]
fn otel_log_level_debug_prints_them() {
    let stderr = stderr_of_child(true);
    assert!(
        stderr.contains("nospan: traces export: batch dropped"),
        "{stderr}"
    );
}
