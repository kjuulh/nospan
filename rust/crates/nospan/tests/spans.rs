//! tracing span fields, span events and status messages are exported with
//! the log rule; nospan's own attributes keep what the capture rules chose.
#![cfg(feature = "tracing")]

mod support;

use nospan::Config;
use opentelemetry_proto::tonic::trace::v1::Span;
use support::{Collector, all_text, string};
use tracing_subscriber::layer::SubscriberExt;

fn run() -> Vec<Span> {
    let collector = Collector::start();
    let config = Config::new("demo", "1").force_allow_flag("token");
    let tel = nospan::init_with_env(config, collector.env(&[("OTEL_LOGS_EXPORTER", "none")]));
    tel.record_flag_values("--token", &["visible".to_owned()]);
    let subscriber = tracing_subscriber::registry().with(tel.layer());
    tracing::subscriber::with_default(subscriber, || {
        let span = tracing::info_span!(
            "work",
            token = "abc",
            note = "password=hunter2",
            otel.status_code = "error",
            otel.status_description = "failed with token=abc",
            otel.status_message = "failed with token=abc",
        );
        span.in_scope(|| tracing::info!(api_key = "k", "login password=hunter2"));
    });
    let _ = tel.finish(0);
    collector.spans()
}

#[test]
fn span_fields_events_and_status_are_scrubbed() {
    let spans = run();
    let work = spans.iter().find(|s| s.name == "work").unwrap();
    let attr = |key| string(&work.attributes, key);
    assert_eq!(attr("token").as_deref(), Some("REDACTED"));
    assert_eq!(attr("note").as_deref(), Some("password=REDACTED"));
    let message = attr("otel.status_message");
    assert_eq!(message.as_deref(), Some("failed with token=REDACTED"));
    let status = work.status.as_ref().unwrap();
    assert_eq!(status.message, "failed with token=REDACTED");
    let event = &work.events[0];
    assert_eq!(event.name, "login password=REDACTED");
    let key = string(&event.attributes, "api_key");
    assert_eq!(key.as_deref(), Some("REDACTED"));
    let text = format!("{} {:?} {:?}", all_text(work), work.events, status);
    assert!(!text.contains("hunter2") && !text.contains("abc"), "{text}");
}

#[test]
fn force_allowed_flag_values_survive() {
    let spans = run();
    let root = spans.iter().find(|s| s.parent_span_id.is_empty()).unwrap();
    let flag = string(&root.attributes, "nospan.cli.flag.token");
    assert_eq!(flag.as_deref(), Some("visible"));
}
