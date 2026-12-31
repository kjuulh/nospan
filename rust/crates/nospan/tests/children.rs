mod support;

use std::{ffi::OsStr, process::Command};

use nospan::Config;
use support::{Collector, PARENT, hex};
use tracing_subscriber::layer::SubscriberExt;

#[test]
fn tracing_spans_and_children_hang_under_the_invocation_span() {
    let collector = Collector::start();
    let env = collector.env(&[("TRACEPARENT", PARENT), ("TRACESTATE", "vendor=1")]);
    let tel = nospan::init_with_env(Config::new("demo", "1"), env);

    let outside = nospan::child_env();
    let subscriber = tracing_subscriber::registry().with(tel.layer());
    let inside = tracing::subscriber::with_default(subscriber, || {
        let _work = tracing::info_span!("work").entered();
        nospan::child_env()
    });
    let mut cmd = Command::new("true");
    cmd.env("TRACESTATE", "stale=1");
    nospan::propagate(&mut cmd);
    let _ = tel.finish(0);

    let spans = collector.spans();
    let root = spans.iter().find(|s| s.name != "work").unwrap();
    let work = spans.iter().find(|s| s.name == "work").unwrap();
    assert_eq!(work.parent_span_id, root.span_id);
    assert_eq!(work.trace_id, root.trace_id);

    let traceparent = |pairs: &[(String, String)]| {
        pairs
            .iter()
            .find(|(k, _)| k == "TRACEPARENT")
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    let trace = hex(&root.trace_id);
    assert_eq!(
        traceparent(&outside),
        format!("00-{trace}-{}-01", hex(&root.span_id))
    );
    assert_eq!(
        traceparent(&inside),
        format!("00-{trace}-{}-01", hex(&work.span_id))
    );

    let envs: Vec<_> = cmd.get_envs().collect();
    let get = |key: &str| {
        envs.iter()
            .find(|(k, _)| *k == OsStr::new(key))
            .map(|(_, v)| *v)
    };
    assert!(get("TRACEPARENT").flatten().is_some());
    assert_eq!(get("TRACESTATE").flatten(), Some(OsStr::new("vendor=1")));
}
