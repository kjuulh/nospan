use std::{borrow::Cow, time::SystemTime};

use opentelemetry::{
    Array, InstrumentationScope, KeyValue, SpanId, Value,
    trace::{Event, SpanContext, SpanKind, Status},
};
use opentelemetry_sdk::trace::{SpanData, SpanEvents, SpanLinks};

use super::scrubbing::scrub_span;

fn span(scope: &'static str, attributes: Vec<KeyValue>) -> SpanData {
    let event = Event::new(
        "login with password=hunter2",
        SystemTime::now(),
        vec![KeyValue::new("session", "s1")],
        0,
    );
    let mut events = SpanEvents::default();
    events.events.push(event);
    SpanData {
        span_context: SpanContext::empty_context(),
        parent_span_id: SpanId::INVALID,
        parent_span_is_remote: false,
        span_kind: SpanKind::Internal,
        name: Cow::Borrowed("work"),
        start_time: SystemTime::now(),
        end_time: SystemTime::now(),
        attributes,
        dropped_attributes_count: 0,
        events,
        links: SpanLinks::default(),
        status: Status::error("failed: token=abc"),
        instrumentation_scope: InstrumentationScope::builder(scope).build(),
    }
}

fn value<'a>(attrs: &'a [KeyValue], key: &str) -> &'a Value {
    &attrs
        .iter()
        .find(|kv| kv.key.as_str() == key)
        .unwrap()
        .value
}

#[test]
fn foreign_spans_get_the_log_rule() {
    let list = Value::Array(Array::String(vec!["api_key=k".into(), "ok".into()]));
    let attrs = vec![
        KeyValue::new("token", "abc"),
        KeyValue::new("note", "password=hunter2"),
        KeyValue::new("list", list),
        KeyValue::new("count", 3),
    ];
    let out = scrub_span(span("nospan.tracing", attrs));
    assert_eq!(value(&out.attributes, "token").as_str(), "REDACTED");
    assert_eq!(value(&out.attributes, "note").as_str(), "password=REDACTED");
    assert_eq!(
        value(&out.attributes, "list").as_str(),
        r#"["api_key=REDACTED","ok"]"#
    );
    assert_eq!(*value(&out.attributes, "count"), Value::I64(3));
    let event = &out.events.events[0];
    assert_eq!(event.name, "login with password=REDACTED");
    assert_eq!(value(&event.attributes, "session").as_str(), "REDACTED");
    assert_eq!(out.status, Status::error("failed: token=REDACTED"));
}

#[test]
fn own_spans_keep_sensitive_names_but_scrub_values() {
    let attrs = vec![
        KeyValue::new("nospan.cli.flag.token", "visible"),
        KeyValue::new("nospan.cli.flag.url", "https://u:p@example.com"),
    ];
    let out = scrub_span(span("nospan", attrs));
    let flag = value(&out.attributes, "nospan.cli.flag.token");
    assert_eq!(flag.as_str(), "visible");
    let url = value(&out.attributes, "nospan.cli.flag.url");
    assert_eq!(url.as_str(), "https://REDACTED:REDACTED@example.com");
}
