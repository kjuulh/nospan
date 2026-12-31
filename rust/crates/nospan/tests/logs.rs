//! tracing events become scrubbed OTel log records with trace context.
#![cfg(feature = "tracing")]

mod support;

use std::{collections::HashMap, fs, path::Path};

use nospan::Config;
use opentelemetry_proto::tonic::common::v1::any_value::Value;
use support::{hex, spool, status, string};
use tracing_subscriber::layer::SubscriberExt;

fn run(spool: &Path, extra: &[(&str, &str)]) {
    let mut vars: HashMap<String, String> = extra
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    vars.insert("NOSPAN_SPOOL".into(), spool.to_str().unwrap().into());
    let tel = nospan::init_with_env(Config::new("demo", "1"), move |k| vars.get(k).cloned());
    let subscriber = tracing_subscriber::registry().with(tel.layer());
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(
            api_token = "t0k",
            user = "bob",
            "fetch https://al:pw@example.com failed"
        );
        let _span = tracing::info_span!("inner").entered();
        tracing::warn!(retries = 3, "inside");
    });
    let _ = tel.finish(0);
}

#[test]
fn events_are_exported_scrubbed_with_trace_ids() {
    let dir = spool::scratch();
    run(&dir, &[]);
    let root = spool::spans(&dir)
        .into_iter()
        .find(|s| s.name != "inner")
        .unwrap();
    let logs = spool::logs(&dir);
    assert_eq!(logs.len(), 2);

    let first = &logs[0];
    assert_eq!(hex(&first.trace_id), hex(&root.trace_id));
    assert_eq!(hex(&first.span_id), hex(&root.span_id));
    assert_eq!(
        string(&first.attributes, "api_token").as_deref(),
        Some("REDACTED")
    );
    assert_eq!(string(&first.attributes, "user").as_deref(), Some("bob"));
    let body = first.body.as_ref().and_then(|b| b.value.clone());
    let expected = "fetch https://REDACTED:REDACTED@example.com failed";
    assert_eq!(body, Some(Value::StringValue(expected.into())));

    let inner = spool::spans(&dir)
        .into_iter()
        .find(|s| s.name == "inner")
        .unwrap();
    assert_eq!(hex(&logs[1].span_id), hex(&inner.span_id));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn logs_exporter_none_turns_only_logs_off() {
    let dir = spool::scratch();
    run(&dir, &[("OTEL_LOGS_EXPORTER", "none")]);
    assert!(spool::logs(&dir).is_empty());
    assert!(!dir.join("logs").exists());
    let names: Vec<String> = spool::spans(&dir).into_iter().map(|s| s.name).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn logs_endpoint_failures_spill_without_traces() {
    let dir = spool::scratch();
    let url = format!("{}/custom/logs", status::serve(503));
    run(
        &dir,
        &[
            ("OTEL_TRACES_EXPORTER", "none"),
            ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", &url),
        ],
    );
    assert_eq!(spool::logs(&dir).len(), 2);
    assert!(!dir.join("traces").exists());
    fs::remove_dir_all(dir).unwrap();
}
