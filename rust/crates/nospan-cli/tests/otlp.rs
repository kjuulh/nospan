//! Endpoint, header and timeout resolution for `ship`.

mod support;

use std::time::Duration;

use nospan_cli::{
    delivery::{Outcome, classify},
    otlp::{DEFAULT_TIMEOUT, parse_headers, target},
    percent::decode,
    spool::Signal,
};
use support::env_of;

#[test]
fn flag_endpoint_is_a_base_url() {
    let env = env_of(&[("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://ignored/x")]);
    let t = target(Signal::Traces, Some("http://c:4318/"), &env).expect("target");
    assert_eq!(t.url, "http://c:4318/v1/traces");
    assert_eq!(t.timeout, DEFAULT_TIMEOUT);
}

#[test]
fn env_endpoints_follow_the_spec() {
    let env = env_of(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://base:4318"),
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "http://logs/custom"),
    ]);
    let url = |s| target(s, None, &env).expect("target").url;
    assert_eq!(url(Signal::Traces), "http://base:4318/v1/traces");
    assert_eq!(url(Signal::Logs), "http://logs/custom");
    assert_eq!(url(Signal::Metrics), "http://base:4318/v1/metrics");
    assert_eq!(target(Signal::Traces, None, &env_of(&[])), None);
}

#[test]
fn signal_headers_and_timeout_override_generic() {
    let env = env_of(&[
        ("OTEL_EXPORTER_OTLP_HEADERS", "a=1"),
        ("OTEL_EXPORTER_OTLP_METRICS_HEADERS", "b=2"),
        ("OTEL_EXPORTER_OTLP_TIMEOUT", "500"),
        ("OTEL_EXPORTER_OTLP_METRICS_TIMEOUT", "250"),
    ]);
    let traces = target(Signal::Traces, Some("http://x"), &env).expect("target");
    assert_eq!(traces.headers, [("a".to_owned(), "1".to_owned())]);
    assert_eq!(traces.timeout, Duration::from_millis(500));
    let metrics = target(Signal::Metrics, Some("http://x"), &env).expect("target");
    assert_eq!(metrics.headers, [("b".to_owned(), "2".to_owned())]);
    assert_eq!(metrics.timeout, Duration::from_millis(250));
}

#[test]
fn headers_are_parsed_and_decoded() {
    let parsed = parse_headers(" authorization = Bearer%20abc ,junk,=x, k=a=b ");
    let pairs: Vec<(&str, &str)> = parsed.iter().map(|(k, v)| (&**k, &**v)).collect();
    assert_eq!(pairs, [("authorization", "Bearer abc"), ("k", "a=b")]);
    assert_eq!(decode("100%25%2Cok%zz%4"), "100%,ok%zz%4");
    assert_eq!(decode("%+1"), "%+1");
}

#[test]
fn statuses_are_classified() {
    assert_eq!(classify(200), Outcome::Delivered);
    assert_eq!(classify(204), Outcome::Delivered);
    for retry in [429, 500, 503, 301, 100] {
        assert!(matches!(classify(retry), Outcome::Retry(_)), "{retry}");
    }
    for reject in [400, 401, 404, 413, 499] {
        assert!(matches!(classify(reject), Outcome::Rejected(_)), "{reject}");
    }
}
