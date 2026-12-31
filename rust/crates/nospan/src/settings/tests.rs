use std::{collections::HashMap, time::Duration};

use super::{Destination, resolve};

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
    assert_eq!(s.destination, Destination::Off);
    assert_eq!(s.flush_timeout, Duration::from_secs(2));
}

#[test]
fn traceparent_alone_is_off() {
    let s = settings(&[(
        "TRACEPARENT",
        "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01",
    )]);
    assert_eq!(s.destination, Destination::Off);
}

#[test]
fn generic_endpoint_gets_signal_path() {
    let s = settings(&[("OTEL_EXPORTER_OTLP_ENDPOINT", "http://127.0.0.1:4318/")]);
    let url = "http://127.0.0.1:4318/v1/traces".to_owned();
    assert_eq!(s.destination, Destination::Otlp { traces_url: url });
}

#[test]
fn signal_endpoint_is_used_as_is() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://b:4318/custom"),
    ]);
    let url = "http://b:4318/custom".to_owned();
    assert_eq!(s.destination, Destination::Otlp { traces_url: url });
}

#[test]
fn sdk_disabled_wins() {
    let s = settings(&[
        ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
        ("OTEL_SDK_DISABLED", "TRUE"),
    ]);
    assert_eq!(s.destination, Destination::Off);
}

#[test]
fn non_otlp_exporter_is_off() {
    for exporter in ["none", "console"] {
        let s = settings(&[
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://a:4318"),
            ("OTEL_TRACES_EXPORTER", exporter),
        ]);
        assert_eq!(s.destination, Destination::Off, "{exporter}");
    }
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
}
