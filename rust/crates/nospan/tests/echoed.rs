//! A failure message that echoes this process's own argument values loses
//! them. Runs this test binary again as a child with an argument we choose.

mod support;

use std::process::Command;

use nospan::Config;
use support::Collector;

const CHILD: &str = "NOSPAN_TEST_ECHOED_CHILD";
const VALUE: &str = "/tmp/nospan-echoed-client-secret";

/// In the child: fail with a message that echoes an argument of its argv.
#[test]
fn child() {
    let Some(url) = std::env::var_os(CHILD) else {
        return;
    };
    let url = url.into_string().unwrap();
    let env = move |key: &str| (key == "OTEL_EXPORTER_OTLP_ENDPOINT").then(|| url.clone());
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    tel.record_invocation(&["demo".into(), "child".into()], &[]);
    tel.fail(format!(
        "read {VALUE}: No such file or directory (os error 2)"
    ));
    let _ = tel.finish(1);
}

#[test]
fn fail_redacts_echoed_argument_values() {
    let collector = Collector::start();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child", "--test-threads=1", VALUE])
        .env(CHILD, collector.url())
        .output()
        .unwrap();
    assert!(output.status.success());
    let span = collector.spans().pop().unwrap();
    let message = span.status.unwrap().message;
    assert_eq!(
        message,
        "read REDACTED: No such file or directory (os error 2)"
    );
}
