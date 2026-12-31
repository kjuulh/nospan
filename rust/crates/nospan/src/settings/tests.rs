use std::{collections::HashMap, time::Duration};

use super::resolve;

mod targets;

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
fn sdk_disabled_wins() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("NOSPAN_SPOOL", "/tmp/spool"),
        ("OTEL_SDK_DISABLED", "TRUE"),
    ]);
    assert_eq!((s.traces, s.logs, s.spool), (None, None, None));
}

#[test]
fn only_otel_log_level_debug_turns_on_diagnostics() {
    assert!(!settings(&[]).debug);
    assert!(!settings(&[("OTEL_LOG_LEVEL", "info")]).debug);
    assert!(settings(&[("OTEL_LOG_LEVEL", "DEBUG")]).debug);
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
