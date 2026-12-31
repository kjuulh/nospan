//! Per-signal destinations.

use std::path::PathBuf;

use super::settings;
use crate::settings::{Target, protocol::grpc_fallback};

#[test]
fn generic_endpoint_gets_signal_path() {
    let s = settings(&[("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:4318/")]);
    assert_eq!(url(&s.traces), "http://127.0.0.1:4318/v1/traces");
    assert_eq!(url(&s.logs), "http://127.0.0.1:4318/v1/logs");
    assert_eq!(url(&s.metrics), "http://127.0.0.1:4318/v1/metrics");
}

#[test]
fn signal_endpoint_is_used_as_is() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://b:4318/custom"),
    ]);
    assert_eq!(url(&s.traces), "http://b:4318/custom");
    assert_eq!(url(&s.logs), "http://a:4318/v1/logs");
}

#[test]
fn non_otlp_exporter_is_off() {
    for exporter in ["none", "console"] {
        let s = settings(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
            ("OTEL_TRACES_EXPORTER", exporter),
        ]);
        assert_eq!(s.traces, None, "{exporter}");
        assert!(s.logs.is_some(), "{exporter}");
    }
}

#[test]
fn logs_endpoint_alone_enables_only_logs() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", "http://l:4318/logs"),
        ("OTEL_LOGS_EXPORTER", "otlp"),
    ]);
    assert_eq!(s.traces, None);
    assert_eq!(url(&s.logs), "http://l:4318/logs");
}

#[test]
fn spool_alone_is_a_destination_for_every_signal() {
    let s = settings(&[
        ("NOSPAN_SPOOL", "/tmp/spool"),
        ("OTEL_LOGS_EXPORTER", "none"),
    ]);
    let spool = Some(PathBuf::from("/tmp/spool"));
    let expected = Some(Target {
        grpc: false,
        url: None,
        spool: spool.clone(),
    });
    assert_eq!(s.traces, expected);
    assert_eq!(s.metrics, expected);
    assert_eq!(s.logs, None);
    assert_eq!(s.spool, spool);
}

#[test]
fn endpoint_and_spool_keep_both() {
    let s = settings(&[
        ("NOSPAN_SPOOL", "/tmp/spool"),
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
    ]);
    let traces = s.traces.unwrap();
    assert_eq!(traces.url.as_deref(), Some("http://a:4318/v1/traces"));
    assert_eq!(traces.spool, Some(PathBuf::from("/tmp/spool")));
}

#[test]
fn target_looks_up_each_signal() {
    use crate::signal::Signal;
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("OTEL_METRICS_EXPORTER", "none"),
    ]);
    assert_eq!(s.target(Signal::Traces), s.traces.as_ref());
    assert_eq!(s.target(Signal::Logs), s.logs.as_ref());
    assert_eq!(s.target(Signal::Metrics), None);
}

fn url(target: &Option<Target>) -> String {
    target
        .as_ref()
        .and_then(|t| t.url.clone())
        .unwrap_or_default()
}

#[test]
fn grpc_uses_the_generic_endpoint_as_is_when_built_in() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4317/"),
        ("OTEL_EXPORTER_OTLP_PROTOCOL", "GRPC"),
        ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "http/protobuf"),
    ]);
    let built_in = cfg!(feature = "grpc");
    let traces = if built_in {
        "http://a:4317"
    } else {
        "http://a:4317/v1/traces"
    };
    assert_eq!(url(&s.traces), traces);
    assert_eq!(url(&s.logs), "http://a:4317/v1/logs");
    assert_eq!(s.traces.as_ref().map(|t| t.grpc), Some(built_in));
    assert_eq!(fallback("OTEL_EXPORTER_OTLP_PROTOCOL", "GRPC"), !built_in);
}

#[test]
fn other_protocols_mean_http() {
    for protocol in ["http/protobuf", "http/json", "grpc-web"] {
        let s = settings(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
            ("OTEL_EXPORTER_OTLP_PROTOCOL", protocol),
        ]);
        assert_eq!(url(&s.traces), "http://a:4318/v1/traces", "{protocol}");
        assert!(
            !fallback("OTEL_EXPORTER_OTLP_PROTOCOL", protocol),
            "{protocol}"
        );
    }
}

/// Whether `key=value` alone asks for gRPC the build doesn't have.
fn fallback(key: &str, value: &str) -> bool {
    grpc_fallback(&|k| (k == key).then(|| value.to_owned()))
}
