//! A successful `exec` ends the invocation as handed over and the new image
//! inherits its context. Runs this test binary again as a child that execs
//! a shell, which prints the TRACEPARENT it was given.
#![cfg(unix)]

mod support;

use std::process::Command;

use nospan::Config;
use support::{Collector, hex, int, string};

const CHILD: &str = "NOSPAN_TEST_HANDOVER_CHILD";

/// In the child: hand the process over to `sh`.
#[test]
fn child() {
    let Some(url) = std::env::var_os(CHILD) else {
        return;
    };
    let url = url.into_string().unwrap();
    let env = move |key: &str| (key == "OTEL_EXPORTER_OTLP_ENDPOINT").then(|| url.clone());
    let _tel = nospan::init_with_env(Config::new("demo", "1"), env);
    let error = nospan::exec(Command::new("sh").args(["-c", "echo \"$TRACEPARENT\""]));
    panic!("exec failed: {error}");
}

#[test]
fn exec_ends_the_span_as_handed_over_and_passes_the_context_on() {
    let collector = Collector::start();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--test-threads=1", "--nocapture"])
        .env(CHILD, collector.url())
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let span = collector.spans().pop().unwrap();
    assert_eq!(
        string(&span.attributes, "nospan.cli.exec").as_deref(),
        Some("sh")
    );
    assert_eq!(int(&span.attributes, "process.exit.code"), None);
    let expected = format!("-{}-{}-", hex(&span.trace_id), hex(&span.span_id));
    assert!(stdout.contains(&expected), "{stdout}");
}
