use std::{collections::HashMap, time::Duration};

use std::path::PathBuf;

use super::{Target, resolve};

fn settings(pairs: &[(&str, &str)]) -> super::Settings {
    let env: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    resolve(&|key| env.get(key).cloned())
}

#[test]
fn empty_environment_is_off() {
    let s = settings(&[]);
    assert_eq!(
        (s.traces, s.logs, s.metrics, s.spool),
        (None, None, None, None)
    );
    assert_eq!(s.flush_timeout, Duration::from_secs(2));
}

#[test]
fn traceparent_alone_is_off() {
    let s = settings(&[(
        "TRACEPARENT",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
    )]);
    assert_eq!(s.traces, None);
}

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
fn sdk_disabled_wins() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("NOSPAN_SPOOL", "/tmp/spool"),
        ("OTEL_SDK_DISABLED", "TRUE"),
    ]);
    assert_eq!((s.traces, s.logs, s.spool), (None, None, None));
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
fn timeout_prefers_signal_value_and_ignores_zero() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_TIMEOUT", "500"),
        ("OTEL_EXPORTER_OTLP_TRACES_TIMEOUT", "250"),
    ]);
    assert_eq!(s.flush_timeout, Duration::from_millis(250));
    let s = settings(&[("OTEL_EXPORTER_OTLP_TIMEOUT", "0")]);
    assert_eq!(s.flush_timeout, Duration::from_secs(2));
}

#[test]
fn capture_is_lowered_never_raised() {
    use crate::Capture;
    assert_eq!(Capture::Names.lowered_by(Some("off")), Capture::Off);
    assert_eq!(Capture::Off.lowered_by(Some("names")), Capture::Off);
    assert_eq!(Capture::Names.lowered_by(Some("redacted")), Capture::Names);
    assert_eq!(Capture::Names.lowered_by(None), Capture::Names);
    assert_eq!(Capture::Allowlist.lowered_by(Some("names")), Capture::Names);
    assert_eq!(Capture::Names.lowered_by(Some("allowlist")), Capture::Names);
    assert_eq!(
        Capture::Allowlist.lowered_by(Some("ALLOWLIST")),
        Capture::Allowlist
    );
}
