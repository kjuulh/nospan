mod support;

use nospan::Config;
use support::{Collector, PARENT, hex, int, string, strings};

const STATUS_ERROR: i32 = 2;

#[test]
fn invocation_span_joins_the_parent_trace() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(
        Config::new("demo", "1.2.3"),
        collector.env(&[("TRACEPARENT", PARENT)]),
    );
    assert!(tel.is_enabled());
    tel.record_invocation(&["demo".into(), "deploy".into()], &["--dry-run".into()]);
    tel.fail("upload failed: token=abc123");
    let _ = tel.finish(3);

    let spans = collector.spans();
    assert_eq!(spans.len(), 1);
    let span = &spans[0];
    assert_eq!(hex(&span.trace_id), "0af7651916cd43dd8448eb211c80319c");
    assert_eq!(hex(&span.parent_span_id), "b7ad6b7169203331");
    assert_eq!(span.name, "demo deploy");
    assert_eq!(int(&span.attributes, "process.exit.code"), Some(3));
    assert_eq!(
        string(&span.attributes, "error.type").as_deref(),
        Some("exit_3")
    );
    assert_eq!(
        string(&span.attributes, "nospan.cli.command").as_deref(),
        Some("demo deploy")
    );
    assert_eq!(
        strings(&span.attributes, "nospan.cli.flags"),
        Some(vec!["--dry-run".into()])
    );
    assert!(int(&span.attributes, "process.pid").is_some());
    assert!(string(&span.attributes, "process.executable.name").is_some());
    let status = span.status.clone().unwrap();
    assert_eq!(status.code, STATUS_ERROR);
    assert_eq!(status.message, "upload failed: token=REDACTED");
    assert_eq!(
        collector.resource_attr("service.name").as_deref(),
        Some("demo")
    );
    assert_eq!(
        collector.resource_attr("service.version").as_deref(),
        Some("1.2.3")
    );
}

#[test]
fn success_leaves_status_unset_and_starts_a_new_trace_without_parent() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let _ = tel.finish(0);

    let span = collector.spans().pop().unwrap();
    assert!(span.parent_span_id.is_empty());
    assert_eq!(int(&span.attributes, "process.exit.code"), Some(0));
    assert_eq!(string(&span.attributes, "error.type"), None);
    assert_eq!(span.status.map(|s| s.code).unwrap_or(0), 0);
}

#[test]
fn capture_off_from_env_drops_command_path() {
    let collector = Collector::start();
    let env = collector.env(&[("NOSPAN_CAPTURE", "off")]);
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);
    tel.record_invocation(&["demo".into(), "deploy".into()], &["--dry-run".into()]);
    tel.set_error_type("timeout");
    let _ = tel.finish(1);

    let span = collector.spans().pop().unwrap();
    assert_ne!(span.name, "demo deploy");
    assert_eq!(string(&span.attributes, "nospan.cli.command"), None);
    assert_eq!(
        string(&span.attributes, "error.type").as_deref(),
        Some("timeout")
    );
}

#[test]
fn spans_carry_the_nospan_scope_and_version() {
    let collector = Collector::start();
    let tel = nospan::init_with_env(Config::new("demo", "1"), collector.env(&[]));
    let _ = tel.finish(0);
    let version = env!("CARGO_PKG_VERSION").to_owned();
    assert_eq!(collector.scopes(), [("nospan".to_owned(), version)]);
}
